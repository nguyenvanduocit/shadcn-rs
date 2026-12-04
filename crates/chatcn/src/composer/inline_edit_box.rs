//! Inline edit box: a document you select in and press Cmd/Ctrl+K to edit with an instruction. The edit streams
//! into the page where it will land, so it is read in context before it is accepted.
//!
//! The page is a real multi-line text field (caret, selection and keys are the engine's). Cmd/Ctrl+K edits the
//! selection, or with nothing selected the paragraph at the caret; an Edit chip shows while text is selected. The box
//! is a labelled dialog the page points to (`described_by`) and it takes focus as it opens. Enter sends the
//! instruction to `on_edit` through an [`EditRequest`] the app answers when it likes, whole or in chunks; while it
//! writes, the page shows the selection struck and the new words after it as they arrive. In review Enter with nothing
//! typed (or Cmd/Ctrl+Enter) accepts, and the new words fade from tinted to plain over 300 ms; Reject or Escape
//! restores the selection; a new instruction asks for a different take, the last one passed as `previous`. Escape
//! stops a running edit, rejects a suggestion or closes the box; focus goes back to the page. A failed edit is an
//! alert that says how to fix it, with Try again.
//!
//! While a session is open the page is read only (the range cannot drift) and is drawn as text with the selection
//! marked, struck or replaced. The box sits in the flow right under the paragraph that holds the end of the
//! selection, lined up with the page's start: gui gives no geometry for a text range, so it cannot sit under the
//! selection's last line nor flip above it, and in the flow it never covers the words after it.
//!
//! Motion: the box enters at 0.97 scale and transparent over 150 ms; streamed words append with no per word
//! effect; after Accept the tint fades over 300 ms. Reduced motion: no scale, and the tint goes at once.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, Key, KeyEvent, Model, NamedKey, NodeRef, Role, Signal, Span, TextField, div,
    icon, span, text, text_bound, text_input, text_spans,
};
use shadcn::ShimmerExt;

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What the app is asked to rewrite. Answer it whole with [`Self::answer`], or in chunks with [`Self::push`] then
/// [`Self::finish`]; or [`Self::fail`]. Once stopped, rejected or replaced by a newer ask it is no longer current and
/// what it sends is dropped.
#[derive(Clone)]
pub struct EditRequest {
    instruction: String,
    selection: String,
    before: String,
    after: String,
    previous: Option<String>,
    id: u64,
    run: Run,
}

impl EditRequest {
    /// What to do with the selection.
    #[must_use]
    pub fn instruction(&self) -> &str {
        &self.instruction
    }

    /// The selected text.
    #[must_use]
    pub fn selection(&self) -> &str {
        &self.selection
    }

    /// The document before the selection.
    #[must_use]
    pub fn before(&self) -> &str {
        &self.before
    }

    /// The document after the selection.
    #[must_use]
    pub fn after(&self) -> &str {
        &self.after
    }

    /// The last take, when this asks for a different one.
    #[must_use]
    pub fn previous(&self) -> Option<&str> {
        self.previous.as_deref()
    }

    /// Whether this ask still stands (not stopped, rejected, closed or replaced): the abort signal.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.run.asked.is_alive() && self.run.asked.get_untracked() == self.id
    }

    /// The next words of the edit.
    pub fn push(&self, chunk: &str) {
        if self.is_current() && self.run.phase.get_untracked() == Phase::Writing {
            self.run.result.update(|r| r.push_str(chunk));
        }
    }

    /// The edit is complete: review it.
    pub fn finish(&self) {
        if self.is_current() && self.run.phase.get_untracked() == Phase::Writing {
            self.run.instruction.set_text("");
            self.run.phase.set(Phase::Review);
        }
    }

    /// The whole edit at once.
    pub fn answer(&self, text: impl Into<String>) {
        if self.is_current() && self.run.phase.get_untracked() == Phase::Writing {
            self.run.result.set(text.into());
            self.finish();
        }
    }

    /// It could not be edited: `why` is shown, or the `failed` label when empty.
    pub fn fail(&self, why: impl Into<String>) {
        if self.is_current() && self.run.phase.get_untracked() == Phase::Writing {
            self.run.error.set(Some(why.into()));
            self.run.phase.set(Phase::Error);
        }
    }
}

/// An accepted edit: the range it replaced (byte offsets in the document before the edit) and the new text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EditAccepted {
    /// Where the replaced range started.
    pub start: usize,
    /// Where it ended.
    pub end: usize,
    /// What took its place.
    pub text: String,
}

/// Open on a selection at mount, or in review with a result.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DefaultEdit {
    /// The selection's start (a byte offset).
    pub start: usize,
    /// Its end.
    pub end: usize,
    /// The instruction already typed.
    pub instruction: Option<String>,
    /// A result to review.
    pub result: Option<String>,
}

impl DefaultEdit {
    /// Open on `start..end`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            ..Self::default()
        }
    }

    setters!(instruction: Option<String>, result: Option<String>);
}

/// Every string, for translation. `{n}`, `{from}` and `{to}` are filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InlineEditBoxLabels {
    /// The page's name.
    pub document: String,
    /// The empty page.
    pub placeholder: String,
    /// The box's name.
    pub dialog: String,
    /// The instruction's placeholder.
    pub ask: String,
    /// The instruction's placeholder in review.
    pub retake: String,
    /// Stop a running edit.
    pub stop: String,
    /// Close the box.
    pub close: String,
    /// While it writes.
    pub writing: String,
    /// The selection's size: `{n} words selected`.
    pub selected: String,
    /// The edit's size: `{from} words to {to}`.
    pub resized: String,
    /// Reject the edit.
    pub reject: String,
    /// Accept the edit.
    pub accept: String,
    /// Ask again after a failure.
    pub try_again: String,
    /// A failure with no reason given.
    pub failed: String,
    /// The chip under a selection.
    pub edit: String,
}

impl Default for InlineEditBoxLabels {
    fn default() -> Self {
        Self {
            document: "Document".to_owned(),
            placeholder: "Write or paste a document\u{2026}".to_owned(),
            dialog: "Edit selection".to_owned(),
            ask: "Change the selection\u{2026}".to_owned(),
            retake: "Ask for a different take\u{2026}".to_owned(),
            stop: "Stop".to_owned(),
            close: "Close".to_owned(),
            writing: "Writing".to_owned(),
            selected: "{n} words selected".to_owned(),
            resized: "{from} words to {to}".to_owned(),
            reject: "Reject".to_owned(),
            accept: "Accept".to_owned(),
            try_again: "Try again".to_owned(),
            failed: "The edit did not come back. Check your connection, then try again.".to_owned(),
            edit: "Edit".to_owned(),
        }
    }
}

/// What the inline edit box shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct InlineEditBoxProps {
    /// No typing; selecting and Cmd/Ctrl+K still work.
    pub read_only: Value<bool>,
    /// Nothing works; the page dims.
    pub disabled: Value<bool>,
    /// The empty page's text; the `placeholder` label when empty.
    pub placeholder: Value<String>,
    /// Open on a selection at mount, or in review.
    pub default_edit: Option<DefaultEdit>,
    /// Every string.
    pub labels: InlineEditBoxLabels,
    /// Asked to rewrite the selection.
    pub on_edit: Option<Callback<EditRequest>>,
    /// An edit accepted.
    pub on_accept: Option<Callback<EditAccepted>>,
}

impl Default for InlineEditBoxProps {
    fn default() -> Self {
        Self {
            read_only: Value::Fixed(false),
            disabled: Value::Fixed(false),
            placeholder: Value::Fixed(String::new()),
            default_edit: None,
            labels: InlineEditBoxLabels::default(),
            on_edit: None,
            on_accept: None,
        }
    }
}

impl InlineEditBoxProps {
    setters!(default_edit: Option<DefaultEdit>, labels: InlineEditBoxLabels);

    /// Set [`read_only`](Self::read_only): a value or a closure.
    #[must_use]
    pub fn read_only<M>(mut self, read_only: impl IntoValue<bool, M>) -> Self {
        self.read_only = read_only.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`placeholder`](Self::placeholder): a value or a closure.
    #[must_use]
    pub fn placeholder<M>(mut self, placeholder: impl IntoValue<String, M>) -> Self {
        self.placeholder = placeholder.into_value();
        self
    }

    /// Set [`on_edit`](Self::on_edit).
    #[must_use]
    pub fn on_edit(mut self, f: impl Fn(EditRequest) + 'static) -> Self {
        self.on_edit = Some(Callback::new(f));
        self
    }

    /// Set [`on_accept`](Self::on_accept).
    #[must_use]
    pub fn on_accept(mut self, f: impl Fn(EditAccepted) + 'static) -> Self {
        self.on_accept = Some(Callback::new(f));
        self
    }
}

/// An inline edit box being built.
#[must_use]
pub struct InlineEditBox {
    props: InlineEditBoxProps,
    value: Bind<String>,
}

/// A document to select in and edit with an instruction. Names: `inline-edit-box`, the page `inline-edit-box-page`,
/// the box `inline-edit-box-prompt`, its field `inline-edit-box-instruction`, its buttons `inline-edit-box-send`,
/// `inline-edit-box-stop`, `inline-edit-box-reject`, `inline-edit-box-accept`, `inline-edit-box-retry`, the chip
/// `inline-edit-box-chip`, the new words `inline-edit-box-added`.
pub fn inline_edit_box(props: InlineEditBoxProps) -> InlineEditBox {
    InlineEditBox {
        props,
        value: Bind::default_value(String::new()),
    }
}

impl InlineEditBox {
    /// The document is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The document starts as `text`, kept by the element.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.value = self.value.with_default(text.into());
        self
    }

    /// Hears every change of the document.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

/// Where a session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Asking,
    Writing,
    Review,
    Error,
    /// Accepted: the tint fades, then the box closes.
    Accepted,
}

/// A session's opening: its range and words then, and what it starts with. The session view is keyed on it; where
/// the words are now is [`Inline::span`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct Opening {
    id: u64,
    start: usize,
    end: usize,
    /// The words selected at the opening: an Accept writes only over these.
    text: String,
    instruction: String,
    result: Option<String>,
}

/// A session's live state, made in the session's own scope (it goes when the box closes).
#[derive(Clone, Copy)]
struct Run {
    phase: Signal<Phase>,
    result: Signal<String>,
    error: Signal<Option<String>>,
    asked: Signal<u64>,
    /// The last instruction sent.
    last: Signal<String>,
    instruction: TextField,
}

/// What the parts share. `Clone`.
#[derive(Clone)]
struct Inline {
    c: ChatcnHandle,
    props: Rc<InlineEditBoxProps>,
    doc: once::UseModel<String>,
    field: TextField,
    open: Signal<Option<Opening>>,
    /// Where the open session's words are in the document now: a change elsewhere (a controlled model) moves it, a
    /// change to the words themselves ends the session.
    span: Signal<(usize, usize)>,
    /// The document Accept is writing, so the change it makes does not end its own session.
    wrote: Signal<Option<String>>,
    /// The selection to put back when the page returns.
    restore: Signal<Option<(usize, usize)>>,
    next: Signal<u64>,
    dialog: NodeRef,
}

/// Words in `s`.
fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// The range `[s, e)` of `old` carried through the change to `new`: an edit wholly before it (an insertion at `s`
/// too) shifts it, one wholly after it (at `e` too) leaves it, and one that touches it ends it (`None`): the words
/// the session edits are no longer there.
///
/// Two snapshots do not say where the edit was when text repeats: `é red` → `é red red` is an insertion anywhere in
/// `[2, 6]` (bytes), and `é red red` → `é red` a deletion of four bytes starting anywhere in `[2, 6]`. So the
/// range is judged against the window every edit that fits could cover, not one guess: the longest common prefix
/// `p` and suffix `q` (each maximal, on char boundaries) and the length `d` the edit removes give starts from
/// `old − q − d` to `p`, so the window is `[old − q − d, p + d]`. A range wholly after the window shifts, one
/// wholly before it stays, and one the window reaches into is stale, so no range is ever carried onto another copy
/// of its words.
pub(crate) fn rebase(old: &str, new: &str, (s, e): (usize, usize)) -> Option<(usize, usize)> {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    if a == b {
        return old.get(s..e).map(|_| (s, e));
    }
    let mut p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while p > 0 && !(old.is_char_boundary(p) && new.is_char_boundary(p)) {
        p = p.saturating_sub(1);
    }
    let mut q = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    while q > 0 && !old.is_char_boundary(a.len().saturating_sub(q)) {
        q = q.saturating_sub(1);
    }
    // The fewest bytes the edit removes: the gap between prefix and suffix, or the shrink when they overlap.
    let d = a
        .len()
        .saturating_sub(q)
        .saturating_sub(p)
        .max(a.len().saturating_sub(b.len()));
    let lo = a.len().saturating_sub(q).saturating_sub(d);
    let hi = p.saturating_add(d).min(a.len());
    let moved = if hi <= s {
        let shift = |x: usize| x.saturating_add(b.len()).saturating_sub(a.len());
        (shift(s), shift(e))
    } else if lo >= e {
        (s, e)
    } else {
        return None;
    };
    // The same words, still on char boundaries, or nothing.
    (new.get(moved.0..moved.1) == old.get(s..e)).then_some(moved)
}

/// The paragraph (a line) around byte `at` of `doc`: its range, or `None` when it is blank.
fn paragraph_at(doc: &str, at: usize) -> Option<(usize, usize)> {
    let at = at.min(doc.len());
    let start = doc
        .get(..at)
        .and_then(|s| s.rfind('\n'))
        .map_or(0, |i| i.saturating_add(1));
    let end = doc
        .get(at..)
        .and_then(|s| s.find('\n'))
        .map_or(doc.len(), |i| at.saturating_add(i));
    let p = doc.get(start..end)?;
    if p.trim().is_empty() {
        return None;
    }
    // Leave the paragraph's own leading and trailing spaces out.
    let lead = p.len().saturating_sub(p.trim_start().len());
    let trail = p.len().saturating_sub(p.trim_end().len());
    Some((start.saturating_add(lead), end.saturating_sub(trail)))
}

/// `doc` cut for a session on `start..end`: before, the selection, after (clamped to char boundaries).
fn cut(doc: &str, start: usize, end: usize) -> (&str, &str, &str) {
    let fix = |mut at: usize| {
        at = at.min(doc.len());
        while !doc.is_char_boundary(at) {
            at = at.saturating_sub(1);
        }
        at
    };
    let (a, b) = (fix(start.min(end)), fix(start.max(end)));
    (
        doc.get(..a).unwrap_or(""),
        doc.get(a..b).unwrap_or(""),
        doc.get(b..).unwrap_or(""),
    )
}

impl Inline {
    fn disabled(&self) -> bool {
        crate::read(&self.props.disabled)
    }

    /// Open a session on the selection, or on the paragraph at the caret.
    fn open_at_caret(&self) -> bool {
        if gui::untracked(|| self.disabled()) || self.open.get_untracked().is_some() {
            return false;
        }
        let (doc, (a, b)) = self.field.edit.with_untracked(|e| (e.text().to_owned(), e.selection()));
        let range = if a == b { paragraph_at(&doc, a) } else { Some((a, b)) };
        let Some((start, end)) = range else { return false };
        let id = self.next.get_untracked().wrapping_add(1);
        self.next.set(id);
        self.span.set((start, end));
        self.open.set(Some(Opening {
            id,
            start,
            end,
            text: cut(&doc, start, end).1.to_owned(),
            instruction: String::new(),
            result: None,
        }));
        true
    }

    /// Close the session; the page gets `selection` back.
    fn close(&self, selection: (usize, usize)) {
        self.restore.set(Some(selection));
        self.open.set(None);
    }

    /// Send the instruction typed (or `again`, the last one) for `o`.
    fn ask(&self, o: &Opening, run: Run, again: bool) {
        let typed = run.instruction.text();
        let instruction = if again || typed.trim().is_empty() {
            run.last.get_untracked()
        } else {
            typed
        };
        if instruction.trim().is_empty() {
            return;
        }
        let previous = matches!(run.phase.get_untracked(), Phase::Review).then(|| run.result.get_untracked());
        let doc = self.doc.get_untracked().unwrap_or_default();
        let (s, e) = self.span.get_untracked();
        let (before, selection, after) = cut(&doc, s, e);
        if selection != o.text {
            // The words are not where the session holds them: ask about nothing else.
            self.close((s, e));
            return;
        }
        let id = run.asked.get_untracked().wrapping_add(1);
        run.asked.set(id);
        run.last.set(instruction.clone());
        run.result.set(String::new());
        run.error.set(None);
        run.phase.set(Phase::Writing);
        if let Some(f) = &self.props.on_edit {
            let _ = f.call(EditRequest {
                instruction,
                selection: selection.to_owned(),
                before: before.to_owned(),
                after: after.to_owned(),
                previous,
                id,
                run,
            });
        }
    }

    /// Stop a running edit: back to asking, the instruction kept.
    fn stop(run: Run) {
        run.asked.update(|a| *a = a.wrapping_add(1));
        run.result.set(String::new());
        run.phase.set(Phase::Asking);
    }

    /// Put the edit in: the tint fades, then the box closes with the caret after the new words.
    fn accept(&self, o: &Opening, run: Run) {
        if run.phase.get_untracked() != Phase::Review {
            return;
        }
        let result = run.result.get_untracked();
        let doc = self.doc.get_untracked().unwrap_or_default();
        let (s, e) = self.span.get_untracked();
        let (before, selected, after) = cut(&doc, s, e);
        if selected != o.text {
            // The words are not where the session holds them: write nothing over other text.
            self.close((s, e));
            return;
        }
        let at = before.len();
        let old_end = at.saturating_add(selected.len());
        let next = format!("{before}{result}{after}");
        let end = at.saturating_add(result.len());
        run.asked.update(|a| *a = a.wrapping_add(1));
        run.phase.set(Phase::Accepted);
        self.span.set((at, end));
        self.wrote.set(Some(next.clone()));
        self.doc.set(next.clone());
        self.field.set_text(next);
        if let Some(f) = &self.props.on_accept {
            let _ = f.call(EditAccepted {
                start: at,
                end: old_end,
                text: result,
            });
        }
        // The session's watch closes the box once the tint has faded, the caret after the new words.
        self.restore.set(Some((end, end)));
    }

    /// Close session `id` if it is still the open one, the page getting back what `restore` holds.
    fn done(&self, id: u64) {
        if self.open.is_alive() && self.open.with_untracked(|s| s.as_ref().map(|s| s.id)) == Some(id) {
            self.open.set(None);
        }
    }

    /// Escape in the box: stop, reject or close. Whether it was taken.
    fn escape(&self, run: Run) -> bool {
        match run.phase.get_untracked() {
            Phase::Writing => Self::stop(run),
            Phase::Asking | Phase::Review | Phase::Error => self.close(self.span.get_untracked()),
            Phase::Accepted => return false,
        }
        true
    }
}

impl IntoElement for InlineEditBox {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let doc = once::use_model(value.clone());
            let first = doc.get_untracked().unwrap_or_default();
            let field = TextField::new(first);
            // The page and the document, kept equal both ways.
            gui::watch(move || field.text(), move |t, _| doc.set(t.clone()));
            gui::watch(
                move || doc.get(),
                move |t, _| {
                    if let Some(t) = t
                        && field.edit.with_untracked(|e| e.text() != *t)
                    {
                        field.set_text(t.clone());
                    }
                },
            );
            let opening = props.default_edit.as_ref().map(|d| {
                let (start, end) = (d.start.min(d.end), d.start.max(d.end));
                let doc = doc.get_untracked().unwrap_or_default();
                Opening {
                    id: 1,
                    start,
                    end,
                    text: cut(&doc, start, end).1.to_owned(),
                    instruction: d.instruction.clone().unwrap_or_default(),
                    result: d.result.clone(),
                }
            });
            let span = Signal::new(opening.as_ref().map_or((0, 0), |o| (o.start, o.end)));
            let open = Signal::new(opening);
            let wrote = Signal::new(None::<String>);
            // A change to the document while a session is open (a controlled model, the app) moves the session's
            // range with its words, or ends the session when it touches them. Accept's own write is not one.
            gui::watch(
                move || doc.get(),
                move |new, old| {
                    if wrote.get_untracked().is_some_and(|w| new.as_ref() == Some(&w)) {
                        wrote.set(None);
                        return;
                    }
                    if open.with_untracked(Option::is_none) {
                        return;
                    }
                    let (new, old) = (new.as_deref().unwrap_or(""), old.as_deref().unwrap_or(""));
                    match rebase(old, new, span.get_untracked()) {
                        Some(moved) => span.set(moved),
                        None => open.set(None),
                    }
                },
            );
            let ui = Inline {
                c,
                props: Rc::new(props),
                doc,
                field,
                span,
                wrote,
                open,
                restore: Signal::new(None),
                next: Signal::new(1),
                dialog: NodeRef::new(),
            };
            let (key_ui, view_ui) = (ui.clone(), ui);
            div()
                .named("inline-edit-box")
                .position(Position::Relative)
                .width(pct(100.0))
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
                .on_key_down(move |ev| {
                    if is_edit_key(ev) {
                        return key_ui.open_at_caret();
                    }
                    false
                })
                .child(dynamic_view(
                    move || view_ui.open.get(),
                    move |o| match o {
                        None => page(&view_ui),
                        Some(o) => session(&view_ui, o),
                    },
                ))
        })
        .into_element()
    }
}

/// Cmd/Ctrl+K.
fn is_edit_key(ev: &KeyEvent) -> bool {
    matches!(&ev.key, Key::Character(ch) if ch.eq_ignore_ascii_case("k")) && ev.modifiers.primary()
}

/// The page's type: 15 px on 24 px lines, padded 16 by 20.
fn page_text<S: Styled>(c: ChatcnHandle, el: S) -> S {
    el.padding_x(20.0)
        .padding_y(16.0)
        .text_size(15.0)
        .line_height(LineHeight::Px(24.0))
        .text_color(move || c.get().fg)
}

/// No session: the page as a text field, and the Edit chip while text is selected.
fn page(ui: &Inline) -> Element {
    let c = ui.c;
    let field = ui.field;
    let (restore, labels) = (ui.restore, ui.props.labels.clone());
    gui::on_mounted(move || {
        // Back from a session: the selection returns and the page has focus.
        if let Some((a, b)) = restore.get_untracked() {
            restore.set(None);
            field.edit.update(|e| {
                e.place(a, false);
                e.place(b, true);
            });
            field.focus.focus();
        }
    });
    let (ph, ro, off, dim, chip_off) = (
        ui.props.placeholder.clone(),
        ui.props.read_only.clone(),
        ui.props.disabled.clone(),
        ui.props.disabled.clone(),
        ui.props.disabled.clone(),
    );
    let fallback = labels.placeholder.clone();
    let area = page_text(
        c,
        text_input(&field)
            .multiline()
            .named("inline-edit-box-page")
            .aria_label(labels.document.clone())
            .placeholder(move || {
                let p = crate::read(&ph);
                if p.is_empty() { fallback.clone() } else { p }
            })
            .placeholder_color(move || Some(c.get().fg_subtle))
            .selection_color(move || Some(c.get().accent.opacity(0.2)))
            .read_only(move || crate::read(&ro))
            .disabled(move || crate::read(&off))
            .width(pct(100.0))
            .min_height(160.0),
    )
    .text_color(move || {
        if crate::read(&dim) {
            c.get().fg_muted
        } else {
            c.get().fg
        }
    });
    let open = ui.clone();
    div()
        .position(Position::Relative)
        .child(area)
        .child(show(
            move || field.edit.with(|e| e.has_selection()) && !crate::read(&chip_off),
            move || {
                let open = open.clone();
                let i = Interaction::new();
                div()
                    .named("inline-edit-box-chip")
                    .interaction(i)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(labels.edit.clone())
                    .position(Position::Absolute)
                    .right(12.0)
                    .bottom(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .height(26.0)
                    .padding_x(8.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().surface)
                    .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .text_size(12.0)
                    .font_weight(500)
                    .text_color(move || c.get().fg)
                    .icon_size(12.0)
                    .cursor(Cursor::Pointer)
                    .animation(motion::fade_in(motion::FAST))
                    .on_click(move |_| {
                        let _ = open.open_at_caret();
                    })
                    .child(icon(Icon::Pencil))
                    .child(text(labels.edit.clone()))
                    .child(kbd(c, &["\u{2318}", "K"], false))
            },
        ))
        .into_element()
}

/// A session: the page drawn with the selection marked, struck or replaced, and the box under its paragraph.
fn session(ui: &Inline, o: &Opening) -> Element {
    let c = ui.c;
    let reviewing = o.result.is_some();
    let run = Run {
        phase: Signal::new(if reviewing { Phase::Review } else { Phase::Asking }),
        result: Signal::new(o.result.clone().unwrap_or_default()),
        error: Signal::new(None),
        asked: Signal::new(0),
        last: Signal::new(o.instruction.clone()),
        instruction: TextField::new(if reviewing {
            String::new()
        } else {
            o.instruction.clone()
        }),
    };
    let instruction = run.instruction;
    gui::on_mounted(move || instruction.focus.focus());
    // Accepted: the box closes once the tint has faded (at once under reduced motion). The timer is the session's,
    // not the pressed button's, which goes with the box.
    let (closer, id) = (ui.clone(), o.id);
    gui::watch(
        move || run.phase.get() == Phase::Accepted,
        move |accepted, _| {
            if !*accepted {
                return;
            }
            if motion::reduced() {
                closer.done(id);
            } else {
                let closer = closer.clone();
                let _ = gui::clock::after(Duration::from_millis(300), move || closer.done(id));
            }
        },
    );
    // The page as it stands, cut at the session's range: a change elsewhere in the document shows, and the range
    // moves with its words (after Accept they are the new words).
    let (doc, at) = (ui.doc, ui.span);
    let pieces = gui::Computed::new(move || {
        let doc = doc.get().unwrap_or_default();
        let (s, e) = at.get();
        let (before, selected, after) = cut(&doc, s, e);
        // The paragraph holding the end of the selection ends the head; the box goes under it.
        let split = after.find('\n').unwrap_or(after.len());
        let (tail, rest) = after.split_at(split);
        Pieces {
            before: before.to_owned(),
            selected: selected.to_owned(),
            tail: tail.to_owned(),
            rest: rest.strip_prefix('\n').unwrap_or(rest).to_owned(),
        }
    });
    let dim = ui.props.disabled.clone();
    let head = dynamic_view(
        move || run.phase.get() == Phase::Accepted,
        move |accepted| {
            let dim = dim.clone();
            if *accepted {
                // The new words, tinted in the first frame, fade to plain.
                let tinted = Signal::new(true);
                gui::on_mounted(move || tinted.set(false));
                return page_text(
                    c,
                    text_spans(move || {
                        let t = c.get();
                        let p = pieces.get();
                        let added = span(p.selected);
                        let added = if tinted.get() {
                            added.text_color(t.status.green.fg).background(t.status.green.bg)
                        } else {
                            added
                        };
                        vec![span(p.before), added, span(p.tail)]
                    })
                    .named("inline-edit-box-accepted")
                    .transition(Properties::COLORS)
                    .duration_ms(300.0),
                )
                .into_element();
            }
            page_text(
                c,
                text_spans(move || {
                    let t = c.get();
                    let result = run.result.get();
                    let p = pieces.get();
                    let mut out: Vec<Span> = vec![span(p.before)];
                    if matches!(run.phase.get(), Phase::Writing | Phase::Review) && !result.is_empty() {
                        // The selection struck (a strike as well as the colour), the new words after it.
                        out.push(
                            span(p.selected)
                                .line_through(true)
                                .text_color(t.status.red.fg)
                                .background(t.status.red.bg),
                        );
                        out.push(span(" "));
                        out.push(span(result).text_color(t.status.green.fg).background(t.status.green.bg));
                    } else {
                        out.push(span(p.selected).background(t.accent.opacity(0.15)));
                    }
                    out.push(span(p.tail));
                    out
                })
                .named("inline-edit-box-marked"),
            )
            .text_color(move || {
                if crate::read(&dim) {
                    c.get().fg_muted
                } else {
                    c.get().fg
                }
            })
            .into_element()
        },
    );
    let dialog = ui.dialog;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_height(160.0)
        .padding_bottom(12.0)
        .child(
            div()
                .named("inline-edit-box-page")
                .described_by(vec![dialog])
                .child(head),
        )
        .child(
            div()
                .padding_x(16.0)
                .child(show(move || run.phase.get() != Phase::Accepted, {
                    let (ui, o) = (ui.clone(), o.clone());
                    move || prompt_box(&ui, &o, run)
                })),
        )
        .child(show(
            move || pieces.with(|p| !p.rest.is_empty()),
            move || page_text(c, text_bound(move || pieces.with(|p| p.rest.clone()))).padding_top(4.0),
        ))
        .into_element()
}

/// The page cut at a session's range: before it, its words, the rest of their paragraph, and the paragraphs after.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Pieces {
    before: String,
    selected: String,
    tail: String,
    rest: String,
}

/// The box: the instruction and its button, then the status line.
fn prompt_box(ui: &Inline, o: &Opening, run: Run) -> Div {
    let c = ui.c;
    let labels = ui.props.labels.clone();
    let keys_ui = ui.clone();
    let (enter_ui, enter_o) = (ui.clone(), o.clone());
    let placeholder = {
        let l = labels.clone();
        move || {
            if run.phase.get() == Phase::Review {
                l.retake.clone()
            } else {
                l.ask.clone()
            }
        }
    };
    let name = placeholder.clone();
    let field = text_input(&run.instruction)
        .named("inline-edit-box-instruction")
        .aria_label(name)
        .placeholder(placeholder)
        .placeholder_color(move || Some(c.get().fg_subtle))
        .read_only(move || run.phase.get() == Phase::Writing)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .height(32.0)
        .text_size(14.0)
        .text_color(move || {
            if run.phase.get() == Phase::Writing {
                c.get().fg_muted
            } else {
                c.get().fg
            }
        })
        .on_key_down(move |ev| {
            if !ev.is(NamedKey::Enter) {
                return false;
            }
            let phase = run.phase.get_untracked();
            let empty = run.instruction.with_value(|t| t.trim().is_empty());
            if ev.modifiers.primary() || (phase == Phase::Review && empty) {
                enter_ui.accept(&enter_o, run);
            } else if phase != Phase::Writing && !empty {
                enter_ui.ask(&enter_o, run, false);
            }
            true
        });
    let (send_ui, send_o, stop_label) = (ui.clone(), o.clone(), labels.stop.clone());
    let send_label = labels.dialog.clone();
    let button = dynamic_view(
        move || run.phase.get() == Phase::Writing,
        move |writing| {
            if *writing {
                icon_button(
                    c,
                    "inline-edit-box-stop",
                    stop_label.clone(),
                    Icon::Square,
                    true,
                    move || {
                        Inline::stop(run);
                    },
                )
                .disabled(false)
                .into_element()
            } else {
                let (ui, o) = (send_ui.clone(), send_o.clone());
                icon_button(
                    c,
                    "inline-edit-box-send",
                    send_label.clone(),
                    Icon::ArrowUp,
                    true,
                    move || {
                        if !run.instruction.with_value(|t| t.trim().is_empty()) {
                            ui.ask(&o, run, false);
                        }
                    },
                )
                .disabled(move || run.instruction.with_value(|t| t.trim().is_empty()))
                .background(move || {
                    let t = c.get();
                    if run.phase.get() == Phase::Review {
                        None
                    } else {
                        Some(t.primary)
                    }
                })
                .text_color(move || {
                    if run.phase.get() == Phase::Review {
                        c.get().fg_muted
                    } else {
                        c.get().primary_fg
                    }
                })
                .into_element()
            }
        },
    );
    let dialog = ui.dialog;
    let b = div()
        .named("inline-edit-box-prompt")
        .node_ref(Some(dialog))
        .role(Role::Dialog)
        .aria_label(labels.dialog)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(384.0)
        .max_width(pct(100.0))
        .margin_top(4.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().surface)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .on_key_down(move |ev| ev.is(NamedKey::Escape) && keys_ui.escape(run))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .padding_y(6.0)
                .padding_left(12.0)
                .padding_right(6.0)
                .child(
                    div()
                        .icon_size(13.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(Icon::Pencil)),
                )
                .child(field)
                .child(button),
        )
        .child(status(ui, o, run));
    if motion::reduced() {
        b.animation(motion::fade_in(motion::FAST))
    } else {
        b.animation(enter_box())
    }
}

/// The box's entry: from 0.97 and transparent over 150 ms.
fn enter_box() -> Animation {
    Animation::new(
        vec![gui::motion::Keyframe::new(
            0.0,
            gui::motion::Pose::default()
                .opacity(Some(0.0))
                .scale(Some(motion::PRESS_SCALE)),
        )],
        motion::FAST,
        motion::EASE_OUT,
    )
}

/// The status line: what is selected, Writing, the edit's size with Reject and Accept, or the error.
fn status(ui: &Inline, o: &Opening, run: Run) -> Div {
    let c = ui.c;
    let labels = ui.props.labels.clone();
    // The session's words stay the same while it is open (a change to them ends it).
    let from = words(&o.text);
    let (ui2, o2) = (ui.clone(), o.clone());
    div()
        .named("inline-edit-box-status")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .min_height(40.0)
        .padding_y(6.0)
        .padding_left(12.0)
        .padding_right(6.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(dynamic_view(
            move || run.phase.get(),
            move |phase| {
                let labels = labels.clone();
                match phase {
                    Phase::Asking => line(
                        text(labels.selected.replace("{n}", &from.to_string())).role(Role::Status),
                        hint(c, "esc", labels.close.clone()),
                    ),
                    Phase::Writing => line(
                        text(labels.writing.clone())
                            .font_weight(500)
                            .shimmer(motion::shimmer())
                            .role(Role::Status),
                        hint(c, "esc", labels.stop),
                    ),
                    Phase::Review | Phase::Accepted => {
                        let (ui, ui_b, o_b) = (ui2.clone(), ui2.clone(), o2.clone());
                        line(
                            text_bound(move || {
                                labels
                                    .resized
                                    .replace("{from}", &from.to_string())
                                    .replace("{to}", &words(&run.result.get()).to_string())
                            })
                            .named("inline-edit-box-size"),
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .child(
                                    text_button(c, "inline-edit-box-reject", false, move || {
                                        let _ = ui.escape(run);
                                    })
                                    .child(text(labels.reject.clone()))
                                    .child(kbd(c, &["esc"], false)),
                                )
                                .child(
                                    text_button(c, "inline-edit-box-accept", true, move || ui_b.accept(&o_b, run))
                                        .child(text(labels.accept))
                                        .child(kbd(c, &["\u{2318}", "\u{21b5}"], true)),
                                ),
                        )
                    }
                    Phase::Error => {
                        let (ui, o) = (ui2.clone(), o2.clone());
                        let failed = labels.failed.clone();
                        line(
                            div()
                                .named("inline-edit-box-error")
                                .role(Role::Alert)
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .gap(8.0)
                                .child(
                                    div()
                                        .padding_top(1.0)
                                        .icon_size(13.0)
                                        .text_color(move || c.get().status.red.fg)
                                        .child(icon(Icon::CircleAlert)),
                                )
                                .child(text_bound(move || {
                                    run.error
                                        .get()
                                        .filter(|e| !e.trim().is_empty())
                                        .unwrap_or_else(|| failed.clone())
                                })),
                            text_button(c, "inline-edit-box-retry", false, move || ui.ask(&o, run, true))
                                .icon_size(13.0)
                                .child(icon(Icon::RotateCcw))
                                .child(text(labels.try_again)),
                        )
                    }
                }
                .into_element()
            },
        ))
}

/// A status line: `lead` grows, `trail` keeps its size.
fn line(lead: impl IntoElement, trail: impl IntoElement) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .child(div().flex_grow(1.0).flex_basis(0.0).min_width(0.0).child(lead))
        .child(div().flex_shrink(0.0).child(trail))
}

/// A key hint: `esc Close`.
fn hint(c: ChatcnHandle, key: &str, what: String) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_right(6.0)
        .text_color(move || c.get().fg_subtle)
        .aria_hidden(true)
        .child(kbd(c, &[key], false))
        .child(text(what))
}

/// Keys drawn as keycaps; on a solid button they take its ink.
fn kbd(c: ChatcnHandle, keys: &[&str], on_solid: bool) -> Div {
    div()
        .display(Display::Flex)
        .gap(2.0)
        .aria_hidden(true)
        .children(keys.iter().map(|k| {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .height(18.0)
                .min_width(18.0)
                .padding_x(4.0)
                .radius(move || c.get().radius.xs)
                .background(move || {
                    if on_solid {
                        c.get().primary_fg.opacity(0.15)
                    } else {
                        c.get().fill
                    }
                })
                .text_size(11.0)
                .text_color(move || {
                    if on_solid {
                        c.get().primary_fg
                    } else {
                        c.get().fg_subtle
                    }
                })
                .child(text((*k).to_owned()))
        }))
}

/// A small text button, solid (Accept) or ghost.
fn text_button(c: ChatcnHandle, name: &'static str, solid: bool, f: impl Fn() + 'static) -> Div {
    let i = Interaction::new();
    let b = div()
        .named(name)
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(24.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.sm)
        .font_weight(500)
        .text_size(12.0)
        .cursor(Cursor::Pointer)
        .background(move || {
            let t = c.get();
            if solid {
                Some(if i.hovered() { t.primary_hover } else { t.primary })
            } else {
                i.hovered().then_some(t.fill_hover)
            }
        })
        .text_color(move || if solid { c.get().primary_fg } else { c.get().fg_muted })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| f());
    motion::pressable(b, i, motion::PRESS_SCALE)
}

/// A 28 px icon button named `label`.
fn icon_button(
    c: ChatcnHandle,
    name: &'static str,
    label: String,
    glyph: Icon,
    solid: bool,
    f: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let b = div()
        .named(name)
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(label)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(28.0)
        .flex_shrink(0.0)
        .hit_slop(8.0)
        .radius(move || c.get().radius.md)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .background(move || solid.then(|| c.get().primary))
        .text_color(move || if solid { c.get().primary_fg } else { c.get().fg_muted })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| f())
        .child(icon(glyph));
    motion::pressable(b, i, motion::PRESS_SCALE)
}

#[cfg(test)]
mod tests {
    use super::{cut, paragraph_at, rebase, words};

    #[test]
    fn the_paragraph_at_the_caret_is_its_line_without_its_edges() {
        let doc = "Title\n\n  We will shut it off.  \nThanks";
        let at = doc.find("shut").unwrap_or(0);
        assert_eq!(
            paragraph_at(doc, at).and_then(|(a, b)| doc.get(a..b)),
            Some("We will shut it off.")
        );
        assert_eq!(paragraph_at(doc, 6), None, "a blank line is no paragraph");
        assert_eq!(
            paragraph_at(doc, doc.len()).and_then(|(a, b)| doc.get(a..b)),
            Some("Thanks")
        );
    }

    #[test]
    fn a_cut_clamps_to_char_boundaries_and_orders_its_ends() {
        let doc = "caf\u{e9} au lait";
        assert_eq!(cut(doc, 4, 0), ("", "caf", "\u{e9} au lait"));
        assert_eq!(cut(doc, 0, 99), ("", doc, ""));
        assert_eq!(words("  two  words "), 2);
    }

    #[test]
    fn rebase_never_moves_a_range_onto_another_copy_of_its_words() {
        // `é red` → `é red red`: the insertion may be before or after the red, so the red is stale.
        assert_eq!(rebase("é red", "é red red", (3, 6)), None);
        // `é red red` → `é red`: either red may be the one deleted.
        assert_eq!(rebase("é red red", "é red", (3, 6)), None);
        assert_eq!(rebase("é red red", "é red", (7, 10)), None);
        // No repetition: an edit before shifts, one after stays, both at the range's edges.
        assert_eq!(rebase("a red b", "xa red b", (2, 5)), Some((3, 6)));
        assert_eq!(rebase("a red b", "a red xb", (2, 5)), Some((2, 5)));
        assert_eq!(rebase("a red", "a redx", (2, 5)), Some((2, 5)));
        assert_eq!(rebase("a red", "a xred", (2, 5)), Some((3, 6)));
        assert_eq!(rebase("a red", "a rod", (2, 5)), None);
        assert_eq!(rebase("a red", "a red", (2, 5)), Some((2, 5)));
    }

    /// A seeded step: the next state and a pick below `n`.
    fn pick(seed: &mut u64, n: usize) -> usize {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(*seed >> 33)
            .unwrap_or(0)
            .checked_rem(n.max(1))
            .unwrap_or(0)
    }

    /// The char boundaries of `s`, its end included.
    fn bounds(s: &str) -> Vec<usize> {
        s.char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(s.len()))
            .collect()
    }

    /// Words, repeated on purpose, some with a two-byte letter.
    const WORDS: [&str; 6] = ["red", "red", "é", "blue", "re", "d"];

    fn phrase(seed: &mut u64, most: usize) -> String {
        let n = pick(seed, most);
        let mut out = String::new();
        for i in 0..n {
            if i > 0 || pick(seed, 3) == 0 {
                out.push(' ');
            }
            out.push_str(WORDS.get(pick(seed, WORDS.len())).copied().unwrap_or("red"));
        }
        out
    }

    #[test]
    fn rebase_keeps_a_range_only_on_the_same_words_the_true_edit_carried() {
        let mut seed = 0x5eed_u64;
        let (mut kept, mut cases) = (0_u32, 0_u32);
        while cases < 20_000 {
            let old = phrase(&mut seed, 6);
            let b = bounds(&old);
            // A range: some whole chars of `old`.
            let (i, j) = (pick(&mut seed, b.len()), pick(&mut seed, b.len()));
            let (Some(&s), Some(&e)) = (b.get(i.min(j)), b.get(i.max(j))) else {
                continue;
            };
            if s == e {
                continue;
            }
            // The true edit: `old[at..to]` becomes `put`, made tight (no shared first or last char), so it is the
            // edit a reader of the two texts would name.
            let (x, y) = (pick(&mut seed, b.len()), pick(&mut seed, b.len()));
            let (Some(&(mut at)), Some(&(mut to))) = (b.get(x.min(y)), b.get(x.max(y))) else {
                continue;
            };
            let mut put = phrase(&mut seed, 3);
            let gone = old.get(at..to).unwrap_or_default().to_owned();
            let head = gone
                .chars()
                .zip(put.chars())
                .take_while(|(g, p)| g == p)
                .map(|(g, _)| g.len_utf8())
                .sum();
            at = at.saturating_add(head);
            put = put.get(head..).unwrap_or_default().to_owned();
            let gone = old.get(at..to).unwrap_or_default().to_owned();
            let tail: usize = gone
                .chars()
                .rev()
                .zip(put.chars().rev())
                .take_while(|(g, p)| g == p)
                .map(|(g, _)| g.len_utf8())
                .sum();
            to = to.saturating_sub(tail);
            put.truncate(put.len().saturating_sub(tail));
            let new = format!(
                "{}{put}{}",
                old.get(..at).unwrap_or_default(),
                old.get(to..).unwrap_or_default()
            );
            cases = cases.saturating_add(1);
            // Where the true edit carries the range: shifted (edit before, an insertion at `s` too), kept (edit
            // after, at `e` too), or gone.
            let truth = if at == to && put.is_empty() {
                Some((s, e))
            } else if to <= s {
                let grow = |v: usize| v.saturating_add(put.len()).saturating_sub(to.saturating_sub(at));
                Some((grow(s), grow(e)))
            } else if at >= e {
                Some((s, e))
            } else {
                None
            };
            let got = rebase(&old, &new, (s, e));
            if let Some(range) = got {
                kept = kept.saturating_add(1);
                assert_eq!(
                    Some(range),
                    truth,
                    "{old:?} [{s}, {e}) → {new:?} (edit [{at}, {to}) → {put:?}): kept on other words"
                );
                assert_eq!(new.get(range.0..range.1), old.get(s..e));
            }
        }
        assert!(kept > 2_000, "most ranges an edit misses are kept: {kept} of {cases}");
    }
}
