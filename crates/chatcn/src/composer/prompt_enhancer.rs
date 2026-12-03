//! Prompt enhancer: a composer that rewrites the prompt in place and shows the rewrite as a word diff, each change
//! kept or dropped on its own, then used.
//!
//! Improve (or Cmd/Ctrl+I) hands the draft to `on_enhance` through an [`EnhanceRequest`] the caller answers when it
//! likes (from a callback, a scripted stream or a server). Nothing shows for the first 300 ms; after that the button
//! says Improving, the draft dims and Escape cancels (the request stops being current). The answer replaces the
//! composer, in its footprint, with the review: a reworded phrase is one change, spaces stay plain. Left/Right move
//! between changes, Space keeps or drops the focused one, Enter uses the result, Escape keeps the draft; the review
//! is one tab stop. Undo stays for six seconds after Use rewrite. A rewrite with no changes says so; a failed one is
//! an alert that says how to fix it.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::{
    Callback, Element, Icon, Key, KeyEvent, Live, NamedKey, NodeRef, Role, Signal, TextField, Toggled, div, icon, span,
    text, text_bound, text_spans,
};

use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, prompt_input, prompt_input_button};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A run of the diff: words both share, or a change by index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffPart {
    /// Text both have.
    Same(String),
    /// The change at this index of [`PromptDiff::changes`].
    Change(usize),
}

/// One change: the words it removes and the words it adds (either may be empty).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromptChange {
    /// The draft's words it replaces.
    pub removed: String,
    /// The rewrite's words.
    pub added: String,
}

impl PromptChange {
    /// What the change does, for a reader: "Add: …", "Remove: …", "Change … to …".
    #[must_use]
    pub fn said(&self) -> String {
        match (self.removed.trim(), self.added.trim()) {
            ("", a) => format!("Add: {a}"),
            (r, "") => format!("Remove: {r}"),
            (r, a) => format!("Change {r} to {a}"),
        }
    }
}

/// A word diff of a draft and its rewrite.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptDiff {
    /// The runs in order.
    pub parts: Vec<DiffPart>,
    /// The changes.
    pub changes: Vec<PromptChange>,
}

/// Words and the spaces between them, as tokens.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (i, ch) in s.char_indices() {
        let is = ch.is_whitespace();
        if space.is_some_and(|w| w != is) {
            out.push(s.get(start..i).unwrap_or(""));
            start = i;
        }
        space = Some(is);
    }
    if start < s.len() {
        out.push(s.get(start..).unwrap_or(""));
    }
    out
}

/// The word diff of `draft` and `rewrite` (longest common subsequence over words and spaces). Adjacent removed and
/// added runs make one change, and a lone space between two changes joins them, so a reworded phrase is one change.
#[must_use]
pub fn diff_prompt(draft: &str, rewrite: &str) -> PromptDiff {
    let (a, b) = (tokens(draft), tokens(rewrite));
    let (n, m) = (a.len(), b.len());
    // lcs[i][j]: the common length of a[i..] and b[j..], flattened.
    let w = m.saturating_add(1);
    let mut lcs = vec![0_u32; n.saturating_add(1).saturating_mul(w)];
    let at = |i: usize, j: usize| i.saturating_mul(w).saturating_add(j);
    // The cell one token further along `a` (`di`) and `b` (`dj`).
    let next = |lcs: &[u32], i: usize, j: usize, di: usize, dj: usize| {
        lcs.get(at(i.saturating_add(di), j.saturating_add(dj)))
            .copied()
            .unwrap_or(0)
    };
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let v = if a.get(i) == b.get(j) {
                next(&lcs, i, j, 1, 1).saturating_add(1)
            } else {
                next(&lcs, i, j, 1, 0).max(next(&lcs, i, j, 0, 1))
            };
            if let Some(cell) = lcs.get_mut(at(i, j)) {
                *cell = v;
            }
        }
    }
    // Walk it: Same, Del or Ins per token.
    enum Op<'a> {
        Same(&'a str),
        Del(&'a str),
        Ins(&'a str),
    }
    let (mut i, mut j) = (0, 0);
    let mut ops = Vec::new();
    while i < n || j < m {
        match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x == y => {
                ops.push(Op::Same(x));
                i = i.saturating_add(1);
                j = j.saturating_add(1);
            }
            (Some(x), Some(_)) if next(&lcs, i, j, 1, 0) >= next(&lcs, i, j, 0, 1) => {
                ops.push(Op::Del(x));
                i = i.saturating_add(1);
            }
            (Some(x), None) => {
                ops.push(Op::Del(x));
                i = i.saturating_add(1);
            }
            (_, Some(y)) => {
                ops.push(Op::Ins(y));
                j = j.saturating_add(1);
            }
            (None, None) => break,
        }
    }
    let mut diff = PromptDiff::default();
    let mut open: Option<PromptChange> = None;
    let mut k = 0;
    while let Some(op) = ops.get(k) {
        match op {
            Op::Same(t) => {
                // A lone space between two changes joins them.
                let joins = t.trim().is_empty()
                    && open.is_some()
                    && matches!(ops.get(k.saturating_add(1)), Some(Op::Del(_) | Op::Ins(_)));
                if joins {
                    if let Some(c) = open.as_mut() {
                        c.removed.push_str(t);
                        c.added.push_str(t);
                    }
                } else {
                    if let Some(c) = open.take() {
                        diff.parts.push(DiffPart::Change(diff.changes.len()));
                        diff.changes.push(c);
                    }
                    match diff.parts.last_mut() {
                        Some(DiffPart::Same(s)) => s.push_str(t),
                        _ => diff.parts.push(DiffPart::Same((*t).to_owned())),
                    }
                }
            }
            Op::Del(t) => open
                .get_or_insert_with(|| PromptChange {
                    removed: String::new(),
                    added: String::new(),
                })
                .removed
                .push_str(t),
            Op::Ins(t) => open
                .get_or_insert_with(|| PromptChange {
                    removed: String::new(),
                    added: String::new(),
                })
                .added
                .push_str(t),
        }
        k = k.saturating_add(1);
    }
    if let Some(c) = open.take() {
        diff.parts.push(DiffPart::Change(diff.changes.len()));
        diff.changes.push(c);
    }
    diff
}

/// The prompt a review gives: each kept change's added words, each dropped one's removed words.
#[must_use]
pub fn compose_prompt(diff: &PromptDiff, kept: &[bool]) -> String {
    diff.parts
        .iter()
        .map(|p| match p {
            DiffPart::Same(s) => s.as_str(),
            DiffPart::Change(i) => diff.changes.get(*i).map_or("", |c| {
                if kept.get(*i).copied().unwrap_or(true) {
                    c.added.as_str()
                } else {
                    c.removed.as_str()
                }
            }),
        })
        .collect()
}

/// One ask to rewrite the draft; answer it with [`Self::answer`] or [`Self::fail`].
#[derive(Clone)]
pub struct EnhanceRequest {
    text: String,
    id: u64,
    asked: Signal<u64>,
    sink: Signal<Option<(u64, Result<String, String>)>>,
}

impl EnhanceRequest {
    /// The draft.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether this ask still stands (not cancelled with Escape): the abort signal.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.asked.is_alive() && self.asked.get_untracked() == self.id
    }

    /// The rewrite.
    pub fn answer(&self, rewrite: impl Into<String>) {
        if self.is_current() {
            self.sink.set(Some((self.id, Ok(rewrite.into()))));
        }
    }

    /// It could not be rewritten: `why` is shown, or the `failed` label when empty.
    pub fn fail(&self, why: impl Into<String>) {
        if self.is_current() {
            self.sink.set(Some((self.id, Err(why.into()))));
        }
    }
}

/// After Use rewrite.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reviewed {
    /// The prompt used.
    pub text: String,
    /// Changes kept.
    pub kept: usize,
    /// Changes in all.
    pub total: usize,
}

/// Every string the element shows or says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromptEnhancerLabels {
    /// The Improve button.
    pub improve: String,
    /// While it works.
    pub improving: String,
    /// Use the result.
    pub use_rewrite: String,
    /// Keep the draft.
    pub keep_mine: String,
    /// The error.
    pub failed: String,
    /// Try again.
    pub retry: String,
    /// A rewrite with no changes.
    pub no_changes: String,
    /// Undo after use.
    pub undo: String,
}

impl Default for PromptEnhancerLabels {
    fn default() -> Self {
        Self {
            improve: "Improve prompt".to_owned(),
            improving: "Improving".to_owned(),
            use_rewrite: "Use rewrite".to_owned(),
            keep_mine: "Keep mine".to_owned(),
            failed: "The prompt could not be improved. Check your connection, then try again.".to_owned(),
            retry: "Try again".to_owned(),
            no_changes: "Your prompt already reads well: nothing to change.".to_owned(),
            undo: "Undo".to_owned(),
        }
    }
}

/// What the enhancer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct PromptEnhancerProps {
    /// The composer underneath: status, disabled, placeholder, `on_submit`, `on_stop`.
    pub prompt: PromptInputProps,
    /// Asked for the rewrite.
    pub on_enhance: Option<Callback<EnhanceRequest>>,
    /// After Use rewrite.
    pub on_reviewed: Option<Callback<Reviewed>>,
    /// Open in review with a rewrite made before mount.
    pub default_rewrite: Option<String>,
    /// Shorter drafts cannot be improved.
    pub min_length: usize,
    /// Every string.
    pub labels: PromptEnhancerLabels,
}

impl Default for PromptEnhancerProps {
    fn default() -> Self {
        Self {
            prompt: PromptInputProps::default(),
            on_enhance: None,
            on_reviewed: None,
            default_rewrite: None,
            min_length: 12,
            labels: PromptEnhancerLabels::default(),
        }
    }
}

impl PromptEnhancerProps {
    setters!(prompt: PromptInputProps, default_rewrite: Option<String>, min_length: usize, labels: PromptEnhancerLabels);

    /// Set [`on_enhance`](Self::on_enhance).
    #[must_use]
    pub fn on_enhance(mut self, f: impl Fn(EnhanceRequest) + 'static) -> Self {
        self.on_enhance = Some(Callback::new(f));
        self
    }

    /// Set [`on_reviewed`](Self::on_reviewed).
    #[must_use]
    pub fn on_reviewed(mut self, f: impl Fn(Reviewed) + 'static) -> Self {
        self.on_reviewed = Some(Callback::new(f));
        self
    }
}

/// Where the enhancer is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    /// Editing (with an optional notice: no changes, or the error).
    Draft,
    /// Waiting for the rewrite.
    Improving,
    /// Reviewing a diff.
    Review,
}

/// The enhancer's state.
#[derive(Clone, Copy)]
struct State {
    draft: Signal<String>,
    phase: Signal<Phase>,
    /// Past 300 ms of waiting: the button says Improving and the draft dims.
    slow: Signal<bool>,
    diff: Signal<PromptDiff>,
    kept: Signal<Vec<bool>>,
    focus: Signal<usize>,
    error: Signal<Option<String>>,
    notice: Signal<bool>,
    /// The draft before Use rewrite, while Undo stands.
    undo: Signal<Option<(u64, String)>>,
    asked: Signal<u64>,
    answer: Signal<Option<(u64, Result<String, String>)>>,
}

/// An enhancer being built.
#[must_use]
pub struct PromptEnhancer {
    props: PromptEnhancerProps,
    default_value: String,
}

/// An enhancer. Names: `prompt-enhancer`, the improve button `prompt-enhancer-improve`, the review
/// `prompt-enhancer-review`, each change `prompt-enhancer-change`.
pub fn prompt_enhancer(props: PromptEnhancerProps) -> PromptEnhancer {
    PromptEnhancer {
        props,
        default_value: String::new(),
    }
}

impl PromptEnhancer {
    /// The draft it starts with.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_value = text.into();
        self
    }
}

impl State {
    fn improve(&self, props: &PromptEnhancerProps) {
        let text = self.draft.get_untracked();
        if text.trim().chars().count() < props.min_length || self.phase.get_untracked() == Phase::Improving {
            return;
        }
        let Some(f) = props.on_enhance.clone() else { return };
        let id = self.asked.get_untracked().wrapping_add(1);
        self.asked.set(id);
        self.error.set(None);
        self.notice.set(false);
        self.slow.set(false);
        self.phase.set(Phase::Improving);
        let _ = f.call(EnhanceRequest {
            text,
            id,
            asked: self.asked,
            sink: self.answer,
        });
    }

    fn cancel(&self) {
        self.asked.update(|a| *a = a.wrapping_add(1));
        self.slow.set(false);
        self.phase.set(Phase::Draft);
    }

    fn review(&self, rewrite: &str) {
        let diff = diff_prompt(&self.draft.get_untracked(), rewrite);
        self.slow.set(false);
        if diff.changes.is_empty() {
            self.notice.set(true);
            self.phase.set(Phase::Draft);
            return;
        }
        self.kept.set(vec![true; diff.changes.len()]);
        self.focus.set(0);
        self.diff.set(diff);
        self.phase.set(Phase::Review);
    }

    fn use_it(&self, props: &PromptEnhancerProps) {
        let (diff, kept) = (self.diff.get_untracked(), self.kept.get_untracked());
        let text = compose_prompt(&diff, &kept);
        let before = self.draft.get_untracked();
        self.undo.set(Some((self.asked.get_untracked(), before)));
        self.draft.set(text.clone());
        self.phase.set(Phase::Draft);
        if let Some(f) = &props.on_reviewed {
            let _ = f.call(Reviewed {
                text,
                kept: kept.iter().filter(|k| **k).count(),
                total: kept.len(),
            });
        }
    }
}

impl IntoElement for PromptEnhancer {
    fn into_element(self) -> Element {
        let Self { props, default_value } = self;
        once::component(move || {
            let c = use_chatcn();
            let state = State {
                draft: Signal::new(default_value.clone()),
                phase: Signal::new(Phase::Draft),
                slow: Signal::new(false),
                diff: Signal::new(PromptDiff::default()),
                kept: Signal::new(Vec::new()),
                focus: Signal::new(0),
                error: Signal::new(None),
                notice: Signal::new(false),
                undo: Signal::new(None),
                asked: Signal::new(0),
                answer: Signal::new(None),
            };
            let props = Rc::new(props);
            if let Some(r) = props.default_rewrite.clone() {
                state.review(&r);
            }
            // Timers live here, owned by the watch that made them, not by the handler's node (the review or the
            // error is gone a frame later): a new ask or a new use cancels the old timer.
            gui::watch(
                move || (state.asked.get(), state.phase.get() == Phase::Improving),
                move |(id, improving), _| {
                    if *improving {
                        let id = *id;
                        gui::clock::after(Duration::from_millis(300), move || {
                            if state.asked.get_untracked() == id && state.phase.get_untracked() == Phase::Improving {
                                state.slow.set(true);
                            }
                        });
                    }
                },
            );
            gui::watch(
                move || state.undo.with(|u| u.as_ref().map(|u| u.0)),
                move |used, _| {
                    if let Some(used) = *used {
                        gui::clock::after(Duration::from_secs(6), move || {
                            if state.undo.with_untracked(|u| u.as_ref().map(|u| u.0)) == Some(used) {
                                state.undo.set(None);
                            }
                        });
                    }
                },
            );
            gui::watch(
                move || state.answer.get(),
                move |a, _| {
                    let Some((id, answer)) = a else { return };
                    if *id != state.asked.get_untracked() || state.phase.get_untracked() != Phase::Improving {
                        return;
                    }
                    match answer {
                        Ok(r) => state.review(r),
                        Err(e) => {
                            state.slow.set(false);
                            state.error.set(Some(e.clone()));
                            state.phase.set(Phase::Draft);
                        }
                    }
                },
            );
            let draft_view = {
                let props = Rc::clone(&props);
                move || composer(c, state, Rc::clone(&props))
            };
            let review_view = {
                let props = Rc::clone(&props);
                move || review(c, state, Rc::clone(&props))
            };
            let labels = props.labels.clone();
            let retry_props = Rc::clone(&props);
            div()
                .named("prompt-enhancer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .width(pct(100.0))
                .min_width(0.0)
                .child(dynamic_view(
                    move || state.phase.get() == Phase::Review,
                    move |r: &bool| {
                        if *r { review_view() } else { draft_view() }
                    },
                ))
                .child(show(
                    move || state.error.with(Option::is_some),
                    move || {
                        let retry = Rc::clone(&retry_props);
                        div()
                            .named("prompt-enhancer-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_x(4.0)
                            .text_size(12.0)
                            .icon_size(14.0)
                            .child(
                                icon(Icon::CircleAlert)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(text_bound({
                                let failed = retry.labels.failed.clone();
                                move || {
                                    state
                                        .error
                                        .get()
                                        .filter(|e| !e.trim().is_empty())
                                        .unwrap_or_else(|| failed.clone())
                                }
                            }))
                            .child(
                                prompt_input_button(Icon::RotateCcw, retry.labels.retry.clone())
                                    .with_label()
                                    .named("prompt-enhancer-retry")
                                    .on_click(move || state.improve(&retry)),
                            )
                    },
                ))
                .child(show(move || state.notice.get(), {
                    let said = labels.no_changes.clone();
                    move || {
                        text(said.clone())
                            .named("prompt-enhancer-notice")
                            .role(Role::Status)
                            .aria_live(Live::Polite)
                            .padding_x(4.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    }
                }))
                .child(dynamic_view(
                    move || state.phase.get(),
                    move |p: &Phase| hints(c, p, &labels),
                ))
        })
        .into_element()
    }
}

/// The key hints under the element, for its phase.
fn hints(c: ChatcnHandle, phase: &Phase, l: &PromptEnhancerLabels) -> Element {
    let keys = |ks: &[&str], label: String| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(shadcn::kbd_group().children(ks.iter().map(|k| shadcn::kbd().child(text((*k).to_owned())))))
            .child(text(label))
    };
    let primary = if cfg!(target_os = "macos") { "\u{2318}" } else { "Ctrl" };
    let row = div()
        .named("prompt-enhancer-hints")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .padding_x(4.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle);
    match phase {
        Phase::Draft => row.child(keys(&[primary, "I"], l.improve.clone())),
        Phase::Improving => row.child(keys(&["esc"], "Cancel".to_owned())),
        Phase::Review => row
            .child(keys(&["Space"], "Keep or drop".to_owned()))
            .child(keys(&["\u{21b5}"], l.use_rewrite.clone()))
            .child(keys(&["esc"], l.keep_mine.clone())),
    }
    .into_element()
}

/// The draft: the composer with Improve and Undo in its toolbar.
fn composer(c: ChatcnHandle, state: State, props: Rc<PromptEnhancerProps>) -> Element {
    let field = TextField::new(state.draft.get_untracked());
    gui::watch(
        move || field.text(),
        move |t, _| {
            state.draft.set(t.clone());
            state.notice.set(false);
        },
    );
    gui::on_mounted(move || {
        // Back from a review: the draft takes focus again.
        if state.diff.with_untracked(|d| !d.changes.is_empty()) {
            field.focus.focus();
        }
    });
    let key_props = Rc::clone(&props);
    let keys = move |_: &PromptInputHandle, ev: &KeyEvent| {
        let m = ev.modifiers;
        if let Key::Character(ch) = &ev.key
            && m.primary()
            && ch.eq_ignore_ascii_case("i")
        {
            state.improve(&key_props);
            return true;
        }
        if ev.is(NamedKey::Escape) && state.phase.get_untracked() == Phase::Improving {
            state.cancel();
            return true;
        }
        false
    };
    let editor = PromptEditor::default().field(field).keys(keys).area(move |_, a| {
        a.opacity(move || if state.slow.get() { 0.5 } else { 1.0 })
            .read_only(move || state.phase.get() == Phase::Improving)
    });
    let tool_props = Rc::clone(&props);
    // A send while a rewrite is pending sends the draft as it stands and ends the ask: an answer after it would
    // review a draft that is already gone.
    let sent_to = props.prompt.on_submit.clone();
    let prompt = props.prompt.clone().on_submit(move |p| {
        if state.phase.get_untracked() == Phase::Improving {
            state.cancel();
        }
        super::files::call(sent_to.as_ref(), p);
    });
    prompt_input(prompt)
        .default_value(state.draft.get_untracked())
        .editor(editor)
        .tools(move || {
            let p = Rc::clone(&tool_props);
            let short = Rc::clone(&tool_props);
            let label = p.labels.improve.clone();
            let improving = p.labels.improving.clone();
            let undo_label = p.labels.undo.clone();
            let improve = div()
                .named("prompt-enhancer-improve")
                .focusable()
                .role(Role::Button)
                .aria_label(label.clone())
                .disabled(move || field.with_value(|t| t.trim().chars().count() < short.min_length))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(32.0)
                .min_width(32.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .icon_size(16.0)
                .text_size(14.0)
                .font_weight(500)
                .cursor(Cursor::Pointer)
                .text_color(move || c.get().fg_muted)
                .on_click(move |_| state.improve(&p))
                .child(dynamic_view(
                    move || state.slow.get(),
                    |slow: &bool| {
                        if *slow {
                            shadcn::spinner().into_element()
                        } else {
                            icon(super::glyphs::wand()).into_element()
                        }
                    },
                ))
                .child(show(move || state.slow.get(), move || text(improving.clone())));
            let undo = show(
                move || state.undo.with(Option::is_some),
                move || {
                    prompt_input_button(super::glyphs::undo_2(), undo_label.clone())
                        .with_label()
                        .named("prompt-enhancer-undo")
                        .on_click(move || {
                            if let Some((_, before)) = state.undo.get_untracked() {
                                state.undo.set(None);
                                field.set_text(before);
                            }
                        })
                },
            );
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(shadcn::tooltip(
                    improve,
                    text(format!(
                        "{label}  {}I",
                        if cfg!(target_os = "macos") { "\u{2318}" } else { "Ctrl+" }
                    )),
                ))
                .child(undo)
        })
        .into_element()
}

/// The review: the diff in the composer's footprint, one tab stop, and its toolbar.
fn review(c: ChatcnHandle, state: State, props: Rc<PromptEnhancerProps>) -> Element {
    let nodes: Vec<NodeRef> = state
        .diff
        .with_untracked(|d| d.changes.iter().map(|_| NodeRef::new()).collect());
    let nodes = Rc::new(nodes);
    let here = gui::FocusHandle::new();
    // A rewrite that was asked for takes focus; one given before mount does not.
    gui::on_mounted(move || {
        if state.asked.get_untracked() > 0 {
            here.focus();
        }
    });
    let toggle = move |i: usize| {
        state.kept.update(|k| {
            if let Some(x) = k.get_mut(i) {
                *x = !*x;
            }
        });
    };
    let parts = state.diff.with_untracked(|d| d.parts.clone());
    let mut line = text("")
        .named("prompt-enhancer-diff")
        .text_size(15.0)
        .line_height(LineHeight::Px(24.0))
        .text_color(move || c.get().fg);
    for p in parts {
        match p {
            DiffPart::Same(s) => line = line.span(s),
            DiffPart::Change(i) => {
                let node = nodes.get(i).copied().unwrap_or_default();
                line = line.child(change_token(c, state, i, node, toggle));
            }
        }
    }
    let use_props = Rc::clone(&props);
    let key_props = Rc::clone(&props);
    let focus_nodes = Rc::clone(&nodes);
    let total = state.diff.with_untracked(|d| d.changes.len());
    let labels = props.labels.clone();
    let all_kept = move || state.kept.with(|k| k.iter().all(|x| *x));
    div()
        .named("prompt-enhancer-review")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .padding_bottom(8.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
        .child(
            div()
                .named("prompt-enhancer-changes")
                .focusable()
                .track_focus(here)
                .role(Role::Group)
                .aria_label("Rewrite changes".to_owned())
                .active_descendant(move || focus_nodes.get(state.focus.get()).copied())
                .radius(move || c.get().radius.md)
                .on_key_down(move |ev| {
                    let n = total.max(1);
                    if ev.is(NamedKey::ArrowRight) {
                        state
                            .focus
                            .update(|f| *f = f.saturating_add(1).checked_rem(n).unwrap_or(0));
                        return true;
                    }
                    if ev.is(NamedKey::ArrowLeft) {
                        state
                            .focus
                            .update(|f| *f = f.checked_sub(1).unwrap_or(n.saturating_sub(1)));
                        return true;
                    }
                    if ev.is(NamedKey::Space) || ev.text.as_deref() == Some(" ") {
                        toggle(state.focus.get_untracked());
                        return true;
                    }
                    if ev.is(NamedKey::Enter) {
                        state.use_it(&key_props);
                        return true;
                    }
                    if ev.is(NamedKey::Escape) {
                        state.phase.set(Phase::Draft);
                        return true;
                    }
                    false
                })
                .child(line),
        )
        .child(
            div()
                .named("prompt-enhancer-toolbar")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || {
                        format!(
                            "{} of {total} changes",
                            state.kept.with(|k| k.iter().filter(|x| **x).count())
                        )
                    })
                    .named("prompt-enhancer-kept")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted),
                )
                .child(
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("prompt-enhancer-all")
                        .child(text_bound(move || {
                            if all_kept() {
                                "Drop all".to_owned()
                            } else {
                                "Keep all".to_owned()
                            }
                        }))
                        .on_click(move |_| {
                            let on = !gui::untrack(all_kept);
                            state.kept.update(|k| k.iter_mut().for_each(|x| *x = on));
                        }),
                )
                .child(div().flex_grow(1.0))
                .child(
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("prompt-enhancer-keep-mine")
                        .child(text(labels.keep_mine.clone()))
                        .on_click(move |_| state.phase.set(Phase::Draft)),
                )
                .child(
                    shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                        .named("prompt-enhancer-use")
                        .child(text(labels.use_rewrite))
                        .on_click(move |_| state.use_it(&use_props)),
                ),
        )
        .into_element()
}

/// One change: kept, the old words struck and the new ones tinted; dropped, the old words back and the new struck.
fn change_token(c: ChatcnHandle, state: State, i: usize, node: NodeRef, toggle: impl Fn(usize) + 'static) -> gui::Div {
    let change = state
        .diff
        .with_untracked(|d| d.changes.get(i).cloned())
        .unwrap_or(PromptChange {
            removed: String::new(),
            added: String::new(),
        });
    let kept = move || state.kept.with(|k| k.get(i).copied().unwrap_or(true));
    let said = change.said();
    let (removed, added) = (change.removed, change.added);
    div()
        .named("prompt-enhancer-change")
        .node_ref(node)
        .role(Role::CheckBox)
        .aria_label(said)
        .aria_checked(move || Some(if kept() { Toggled::True } else { Toggled::False }))
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .gap(4.0)
        .radius(move || c.get().radius.xs)
        .ring(move || (state.focus.get() == i).then(|| Ring::new(1.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .on_click(move |_| {
            state.focus.set(i);
            toggle(i);
        })
        .child(
            text_spans(move || {
                let t = c.get();
                let on = kept();
                let mut out = Vec::new();
                if !removed.trim().is_empty() {
                    let s = span(removed.trim().to_owned());
                    out.push(if on {
                        s.line_through(true)
                            .text_color(t.status.red.fg)
                            .background(t.status.red.bg)
                    } else {
                        s.text_color(t.fg)
                    });
                }
                if !removed.trim().is_empty() && !added.trim().is_empty() {
                    out.push(span(" "));
                }
                if !added.trim().is_empty() {
                    let s = span(added.trim().to_owned());
                    out.push(if on {
                        s.text_color(t.status.green.fg).background(t.status.green.bg)
                    } else {
                        s.line_through(true).text_color(t.fg_subtle)
                    });
                }
                out
            })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0),
        )
}
