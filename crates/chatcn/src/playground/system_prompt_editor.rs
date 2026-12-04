//! System prompt editor: a plain text area for system prompts with `{{variable}}` highlighting, a token count
//! against a budget, optional line numbers, version history with restore, unsaved changes and Cmd/Ctrl+S to save.
//!
//! `value` is the saved prompt and the editor keeps its own draft: Unsaved changes with Discard while they differ,
//! Save and Cmd/Ctrl+S (never while an input method composes) hand the draft to `on_save`, whose handle answers
//! saved or failed, now or later. When `value` changes from outside, a clean draft follows it and a dirty one is
//! kept. Restoring a version loads it as an unsaved draft.
//!
//! The highlighting is drawn in the text area's own box: tints behind the text (blue for a known variable, amber for
//! an unknown one) and, over it, the braces and XML-style tags in recessive ink and an unknown name underlined in
//! amber, each glyph drawn exactly over its own, so the caret, selection, undo and input methods stay the field's.
//! Both layers are hidden from readers, who hear the prompt once. Line numbers count lines written, not lines on
//! screen: a wrapped line keeps one number. The box grows to `max_height` and then scrolls as one, text and marks
//! together.
//!
//! The token count is a meter with the full count as its text, amber from 80% of the budget and red past it with the
//! overage; the default count is four characters a token, marked `≈`. Save state is said in a polite live region.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Div, Element, Icon, Key, KeyEvent, Role, Signal, Span, TextField, ValueRange, clock, div, icon, span,
    text_bound, text_input, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button, kbd};

use super::parts::{count, group_digits};
use crate::composer::estimate_tokens;
use crate::composer::rich_prompt_input::variables;
use crate::content::code_block::copy_button;
use crate::conversation::parts::announcer;
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::research::glyphs;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// A saved version of a prompt.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptVersion {
    /// Unique among the versions.
    pub id: String,
    /// The prompt as saved.
    pub content: String,
    /// When, as said (`2 h ago`).
    pub saved_at: String,
    /// Who saved it.
    pub author: Option<String>,
    /// Its name (`v12`, `Before the refund rule`).
    pub label: Option<String>,
}

impl PromptVersion {
    /// Version `id` holding `content`, saved at `saved_at`.
    #[must_use]
    pub fn new(id: impl Into<String>, content: impl Into<String>, saved_at: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            content: content.into(),
            saved_at: saved_at.into(),
            ..Self::default()
        }
    }

    setters!(author: Option<String>, label: Option<String>);
}

/// One save of a draft, handed to `on_save`: answer it once, now or later.
#[derive(Clone, Copy)]
pub struct PromptSave {
    generation: u64,
    live: Signal<u64>,
    done: Signal<Option<(u64, Result<(), String>)>>,
}

impl PromptSave {
    /// Whether this is the editor's latest save and the editor is still there.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.live.is_alive() && self.live.get_untracked() == self.generation
    }

    /// Stored: the draft becomes the saved prompt.
    pub fn saved(&self) {
        self.answer(Ok(()));
    }

    /// Not stored: `message` says why, and the draft is kept.
    pub fn fail(&self, message: impl Into<String>) {
        self.answer(Err(message.into()));
    }

    /// The first answer to the latest save counts; later ones, and any after the editor is gone, are dropped.
    fn answer(&self, result: Result<(), String>) {
        if !self.is_current() || !self.done.is_alive() {
            return;
        }
        let answered = self
            .done
            .with_untracked(|d| d.as_ref().is_some_and(|(g, _)| *g == self.generation));
        if !answered {
            self.done.set(Some((self.generation, result)));
        }
    }
}

/// How a run of a prompt is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Plain,
    /// The `{{` and `}}` of a variable, known or not.
    Brace(bool),
    /// A variable's name, known or not.
    Name(bool),
    /// `<rules>`, `</context>`.
    Tag,
}

/// The XML-style tags in `text`: `<name>` and `</name>`, a letter first, then letters, digits, `_` and `-`.
fn tags(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b.get(i) == Some(&b'<') {
            let mut j = i.saturating_add(1);
            if b.get(j) == Some(&b'/') {
                j = j.saturating_add(1);
            }
            let start = j;
            if b.get(j).is_some_and(u8::is_ascii_alphabetic) {
                while b
                    .get(j)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
                {
                    j = j.saturating_add(1);
                }
                if j > start && b.get(j) == Some(&b'>') {
                    out.push((i, j.saturating_add(1)));
                    i = j.saturating_add(1);
                    continue;
                }
            }
        }
        i = i.saturating_add(1);
    }
    out
}

/// `text` in marked runs; `known` lists the known names (none: every name is known).
fn runs(text: &str, known: Option<&[String]>) -> Vec<(String, Mark)> {
    let is_known = |n: &str| known.is_none_or(|k| k.iter().any(|x| x == n));
    let mut marks: Vec<(usize, usize, Mark)> = Vec::new();
    for (s, e, name) in variables(text) {
        let k = is_known(&name);
        marks.push((s, s.saturating_add(2), Mark::Brace(k)));
        marks.push((s.saturating_add(2), e.saturating_sub(2), Mark::Name(k)));
        marks.push((e.saturating_sub(2), e, Mark::Brace(k)));
    }
    marks.extend(tags(text).into_iter().map(|(s, e)| (s, e, Mark::Tag)));
    marks.sort_by_key(|m| m.0);
    let mut out = Vec::new();
    let mut at = 0;
    for (s, e, m) in marks {
        if s < at {
            continue;
        }
        if s > at {
            out.push((text.get(at..s).unwrap_or("").to_owned(), Mark::Plain));
        }
        out.push((text.get(s..e).unwrap_or("").to_owned(), m));
        at = e;
    }
    if at < text.len() {
        out.push((text.get(at..).unwrap_or("").to_owned(), Mark::Plain));
    }
    out
}

/// The variable names of a prompt, each once, in order.
#[must_use]
pub fn prompt_variables(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, _, n) in variables(text) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Where a save stands.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SaveState {
    Idle,
    Saving,
    Saved,
    Failed(String),
}

/// A tokenizer: the tokens of a text.
type Counter = Rc<dyn Fn(&str) -> usize>;

/// A system prompt editor being built.
#[must_use = "the editor does nothing until placed"]
pub struct SystemPromptEditor {
    value: Option<Value<String>>,
    default_value: String,
    on_draft_change: Option<Callback<String>>,
    on_save: Option<Rc<dyn Fn(String, PromptSave)>>,
    versions: Value<Vec<PromptVersion>>,
    on_restore: Option<Callback<PromptVersion>>,
    count_tokens: Option<Counter>,
    token_budget: Value<Option<usize>>,
    line_numbers: Value<bool>,
    variables: Value<Option<Vec<String>>>,
    title: Value<String>,
    placeholder: Value<String>,
    max_height: f32,
    min_height: f32,
    read_only: Value<bool>,
    disabled: Value<bool>,
}

/// A system prompt editor.
pub fn system_prompt_editor() -> SystemPromptEditor {
    SystemPromptEditor {
        value: None,
        default_value: String::new(),
        on_draft_change: None,
        on_save: None,
        versions: Value::Fixed(Vec::new()),
        on_restore: None,
        count_tokens: None,
        token_budget: Value::Fixed(None),
        line_numbers: Value::Fixed(false),
        variables: Value::Fixed(None),
        title: Value::Fixed("System prompt".to_owned()),
        placeholder: Value::Fixed(String::new()),
        max_height: 360.0,
        min_height: 160.0,
        read_only: Value::Fixed(false),
        disabled: Value::Fixed(false),
    }
}

macro_rules! value_setter {
    ($($(#[$doc:meta])* $field:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            pub fn $field<M>(mut self, v: impl IntoValue<$ty, M>) -> Self {
                self.$field = v.into_value();
                self
            }
        )+
    };
}

impl SystemPromptEditor {
    value_setter!(
        /// Saved versions, newest first.
        versions: Vec<PromptVersion>,
        /// Amber from 80% of it, red past it.
        token_budget: Option<usize>,
        /// Numbers the lines written.
        line_numbers: bool,
        /// The known names; none treats every name as known.
        variables: Option<Vec<String>>,
        /// The header's label, which also names the text area ("System prompt").
        title: String,
        /// Shown while empty.
        placeholder: String,
        /// Read, select and copy only.
        read_only: bool,
        /// Nothing works.
        disabled: bool,
    );

    /// The saved prompt, the caller's.
    pub fn value<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.value = Some(v.into_value());
        self
    }

    /// The saved prompt at the start, kept by the editor.
    pub fn default_value(mut self, v: impl Into<String>) -> Self {
        self.default_value = v.into();
        self
    }

    /// Hears every edit of the draft.
    pub fn on_draft_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_draft_change = Some(Callback::new(f));
        self
    }

    /// Shows Save: called with the draft and a handle to answer.
    pub fn on_save(mut self, f: impl Fn(String, PromptSave) + 'static) -> Self {
        self.on_save = Some(Rc::new(f));
        self
    }

    /// Hears a version restored as the draft.
    pub fn on_restore(mut self, f: impl Fn(PromptVersion) + 'static) -> Self {
        self.on_restore = Some(Callback::new(f));
        self
    }

    /// A real tokenizer, instead of four characters a token.
    pub fn count_tokens(mut self, f: impl Fn(&str) -> usize + 'static) -> Self {
        self.count_tokens = Some(Rc::new(f));
        self
    }

    /// Scrolls past this height, px (360).
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px;
        self
    }

    /// At least this height, px (160).
    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height = px;
        self
    }
}

const SIZE: f32 = 13.0;
const LINE: f32 = 20.0;
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 12.0;
/// A digit of the gutter, the mono face at 13 px.
const DIGIT: f32 = 8.0;

#[derive(Clone)]
struct Cx {
    c: ChatcnHandle,
    me: Rc<SystemPromptEditor>,
    field: TextField,
    saved: Signal<String>,
    state: Signal<SaveState>,
    live: Signal<u64>,
    done: Signal<Option<(u64, Result<(), String>)>>,
    /// The latest save: the baseline revision it started at and the draft it stores.
    pending: Signal<(u64, String)>,
    /// The baseline's revision, outside the graph: one more on every caller value and every baseline change, even
    /// a change back to equal text, so a save outrun by the caller is told apart from one that was not.
    revision: Rc<Cell<u64>>,
    /// The revision at which the caller set its value to the draft being saved (it adopted the draft), if it did.
    adopted: Rc<Cell<Option<u64>>>,
}

/// One more revision of the baseline.
fn bump(revision: &Cell<u64>) {
    revision.set(revision.get().wrapping_add(1));
}

impl Cx {
    fn known(&self) -> Option<Vec<String>> {
        crate::read(&self.me.variables)
    }

    fn dirty(&self) -> bool {
        let saved = self.saved.get();
        self.field.with_value(|t| t != saved)
    }

    fn locked(&self) -> bool {
        crate::read(&self.me.read_only) || crate::read(&self.me.disabled)
    }

    fn tokens(&self) -> usize {
        self.field.with_value(|t| match &self.me.count_tokens {
            Some(f) => f(t),
            None => estimate_tokens(t),
        })
    }

    /// The gutter's width, numbers on.
    fn gutter(&self) -> f32 {
        if !crate::read(&self.me.line_numbers) {
            return 0.0;
        }
        let lines = self.field.with_value(|t| t.split('\n').count());
        let digits = u16::try_from(lines.to_string().len()).map_or(4.0, f32::from).max(2.0);
        digits * DIGIT + 12.0
    }

    /// Save the draft: not while locked, saving, composing or clean.
    fn save(&self) {
        let Some(f) = self.me.on_save.clone() else {
            return;
        };
        let composing = self.field.edit.with_untracked(|e| e.preedit().is_some());
        let busy = self.state.with_untracked(|s| *s == SaveState::Saving);
        if gui::untrack(|| self.locked() || !self.dirty()) || composing || busy {
            return;
        }
        let content = self.field.edit.with_untracked(|e| e.text().to_owned());
        let generation = self.live.get_untracked().wrapping_add(1);
        self.live.set(generation);
        self.adopted.set(None);
        self.pending.set((self.revision.get(), content.clone()));
        self.state.set(SaveState::Saving);
        f(
            content,
            PromptSave {
                generation,
                live: self.live,
                done: self.done,
            },
        );
    }
}

impl IntoElement for SystemPromptEditor {
    fn into_element(self) -> Element {
        let me = Rc::new(self);
        once::component(move || {
            let start = me
                .value
                .as_ref()
                .map_or_else(|| me.default_value.clone(), |v| gui::untrack(|| crate::read(v)));
            let cx = Cx {
                c: use_chatcn(),
                me: me.clone(),
                field: TextField::new(start.clone()),
                saved: Signal::new(start),
                state: Signal::new(SaveState::Idle),
                live: Signal::new(0),
                done: Signal::new(None),
                pending: Signal::new((0, String::new())),
                revision: Rc::default(),
                adopted: Rc::default(),
            };
            let c = cx.c;
            // A clean draft follows the saved prompt; a dirty one is kept.
            if let Some(v) = me.value.clone() {
                let (field, saved, revision) = (cx.field, cx.saved, cx.revision.clone());
                let (pending, state, adopted) = (cx.pending, cx.state, cx.adopted.clone());
                let _ = gui::watch(
                    move || crate::read(&v),
                    move |new: &String, _| {
                        bump(&revision);
                        let saving = state.with_untracked(|s| *s == SaveState::Saving);
                        if saving && pending.with_untracked(|(_, draft)| draft == new) {
                            adopted.set(Some(revision.get()));
                        }
                        let clean = field.edit.with_untracked(|e| e.text() == saved.get_untracked());
                        saved.set(new.clone());
                        if clean {
                            field.set_text(new.clone());
                        }
                    },
                );
            }
            {
                let w = cx.clone();
                let _ = gui::watch(move || w.field.text(), {
                    let w = cx.clone();
                    move |new: &String, _| {
                        if matches!(w.state.get_untracked(), SaveState::Failed(_)) {
                            w.state.set(SaveState::Idle);
                        }
                        if let Some(f) = &w.me.on_draft_change {
                            let _ = f.call(new.clone());
                        }
                    }
                });
            }
            {
                let (done, live, saved, pending, state) = (cx.done, cx.live, cx.saved, cx.pending, cx.state);
                let (revision, adopted) = (cx.revision.clone(), cx.adopted.clone());
                let _ = gui::watch(move || done.get(), {
                    move |answer: &Option<(u64, Result<(), String>)>, _| {
                        let Some((generation, result)) = answer.clone() else {
                            return;
                        };
                        if generation != live.get_untracked() {
                            return;
                        }
                        // An answer counts only if the baseline has not moved since the save started (by
                        // revision, not text: A to B and back to A has moved), or moved once, by the caller
                        // adopting the draft being saved. Otherwise the caller's newer value wins, the answer is
                        // dropped, and the editor stops saving.
                        let (started, content) = pending.get_untracked();
                        let now = revision.get();
                        let adopting = now == started.wrapping_add(1) && adopted.get() == Some(now);
                        adopted.set(None);
                        if now != started && !adopting {
                            state.set(SaveState::Idle);
                            return;
                        }
                        match result {
                            Ok(()) => {
                                bump(&revision);
                                saved.set(content);
                                state.set(SaveState::Saved);
                                let _ = clock::after(Duration::from_secs(2), move || {
                                    if state.is_alive()
                                        && live.get_untracked() == generation
                                        && state.with_untracked(|s| *s == SaveState::Saved)
                                    {
                                        state.set(SaveState::Idle);
                                    }
                                });
                            }
                            Err(m) => state.set(SaveState::Failed(m)),
                        }
                    }
                });
            }
            let keys = cx.clone();
            let faded = me.clone();
            div()
                .named("system-prompt-editor")
                .role(Role::Group)
                .aria_label(move || Some(crate::read(&me.title)))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .opacity(move || if crate::read(&faded.disabled) { 0.6 } else { 1.0 })
                .on_key_down(move |ev: &KeyEvent| {
                    let s = matches!(&ev.key, Key::Character(ch) if ch.eq_ignore_ascii_case("s"));
                    if s && ev.modifiers.primary() && !ev.modifiers.alt {
                        keys.save();
                        return true;
                    }
                    false
                })
                .child(header(cx.clone()))
                .child(body(cx.clone()))
                .child(footer(cx))
        })
        .into_element()
    }
}

/// The title, the variable count, History and Copy.
fn header(cx: Cx) -> Div {
    let c = cx.c;
    let (v1, v2, v3, r, h, cp) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let count = move || {
        let names = v1.field.with_value(prompt_variables);
        match names.len() {
            0 => String::new(),
            1 => "1 variable".to_owned(),
            n => format!("{n} variables"),
        }
    };
    let unknown = move || {
        let known = v2.known();
        let names = v2.field.with_value(prompt_variables);
        known.map_or(0, |k| names.iter().filter(|n| !k.contains(n)).count())
    };
    let unknown2 = unknown.clone();
    let field = cp.field;
    div()
        .named("system-prompt-editor-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(44.0)
        .padding_x(PAD_X)
        .padding_y(6.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            text_bound({
                let me = cx.me;
                move || crate::read(&me.title)
            })
            .text_size(13.0)
            .font_weight(600),
        )
        .child(show(
            move || crate::read(&r.me.read_only),
            move || {
                gui::text("Read only")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(
            div()
                .named("system-prompt-editor-variables")
                .display(Display::Flex)
                .text_size(12.0)
                .min_width(0.0)
                .child(text_bound(count).text_color(move || c.get().fg_subtle))
                .child(show(
                    move || unknown() > 0,
                    move || {
                        let unknown = unknown2.clone();
                        text_bound(move || format!(", {} unknown", unknown()))
                            .named("system-prompt-editor-unknown")
                            .text_color(move || c.get().status.amber.fg)
                    },
                )),
        )
        .child(div().flex_grow(1.0))
        .child(show(
            move || !crate::read(&v3.me.versions).is_empty(),
            move || history(h.clone()),
        ))
        .child(copy_button(c, use_copy(), move || field.text()))
}

/// The History menu: a version restores as an unsaved draft.
fn history(cx: Cx) -> Element {
    let c = cx.c;
    let list = cx.clone();
    dynamic_view(
        move || crate::read(&list.me.versions),
        move |versions: &Vec<PromptVersion>| {
            let content = versions.iter().fold(menu_content().min_width(240.0), |m, v| {
                let pick = cx.clone();
                let chosen = v.clone();
                let label = v.label.clone().unwrap_or_else(|| v.saved_at.clone());
                let meta = match (&v.label, &v.author) {
                    (Some(_), Some(a)) => format!("{}, {a}", v.saved_at),
                    (Some(_), None) => v.saved_at.clone(),
                    (None, Some(a)) => a.clone(),
                    (None, None) => String::new(),
                };
                m.child(
                    menu_item(&v.id, MenuItem::default())
                        .on_select(move |_: shadcn::SelectEvent| {
                            pick.field.set_text(chosen.content.clone());
                            if let Some(f) = &pick.me.on_restore {
                                let _ = f.call(chosen.clone());
                            }
                        })
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .child(gui::text(label))
                                .child(gui::text(meta).text_size(12.0).text_color(move || c.get().fg_subtle)),
                        ),
                )
            });
            let trigger = button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("system-prompt-editor-history")
                .icon_start(icon(glyphs::history()))
                .child("History")
                .child(icon(Icon::ChevronDown).size(14.0).aria_hidden(true));
            menu().child(menu_trigger(trigger)).child(content).into_element()
        },
    )
    .into_element()
}

/// One line's tints, in the field's text ink made clear.
fn tints(t: &ChatcnTokens, line: &str, known: Option<&[String]>) -> Vec<Span> {
    runs(line, known)
        .into_iter()
        .map(|(s, m)| {
            let sp = span(s).text_color(gui::Color::TRANSPARENT);
            match m {
                Mark::Brace(true) | Mark::Name(true) => sp.background(t.status.blue.bg),
                Mark::Brace(false) | Mark::Name(false) => sp.background(t.status.amber.bg),
                Mark::Plain | Mark::Tag => sp,
            }
        })
        .collect()
}

/// The marks drawn over the text's own glyphs: recessive braces and tags, coloured names, unknown ones underlined.
fn inks(t: &ChatcnTokens, text: &str, known: Option<&[String]>) -> Vec<Span> {
    runs(text, known)
        .into_iter()
        .map(|(s, m)| {
            let sp = span(s);
            match m {
                Mark::Plain => sp.text_color(gui::Color::TRANSPARENT),
                Mark::Brace(_) | Mark::Tag => sp.text_color(t.fg_subtle),
                Mark::Name(true) => sp.text_color(t.status.blue.fg),
                Mark::Name(false) => sp.text_color(t.status.amber.fg).underline(true).underline_offset(2.0),
            }
        })
        .collect()
}

/// The text area, its marks and its gutter, scrolling as one.
fn body(cx: Cx) -> Div {
    let c = cx.c;
    let field = cx.field;
    let (g1, g2, g3, l1, k1, k2, ro, dis) = (
        cx.clone(),
        cx.clone(),
        cx.clone(),
        cx.clone(),
        cx.clone(),
        cx.clone(),
        cx.me.clone(),
        cx.me.clone(),
    );
    let lines = move || {
        l1.field.with_value(|t| {
            t.split('\n')
                .map(str::to_owned)
                .enumerate()
                .collect::<Vec<(usize, String)>>()
        })
    };
    let numbers = cx.clone();
    let behind = div()
        .named("system-prompt-editor-marks")
        .aria_hidden(true)
        .pass_through()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0)
        .padding_y(PAD_Y)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            lines,
            |l: &(usize, String)| l.0,
            move |row| {
                let (n, k, pad) = (numbers.clone(), k1.clone(), k1.me.clone());
                div()
                    .display(Display::Flex)
                    .min_height(LINE)
                    .child(show(
                        {
                            let n = n.clone();
                            move || crate::read(&n.me.line_numbers)
                        },
                        move || {
                            let n = n.clone();
                            text_bound(move || row.with_item(|l| l.0.saturating_add(1).to_string()))
                                .named("system-prompt-editor-line-number")
                                .flex_shrink(0.0)
                                .width(move || n.gutter())
                                .padding_left(PAD_X)
                                .text_align(TextAlign::Right)
                                .text_size(SIZE)
                                .line_height(LineHeight::Px(LINE))
                                .font_family(move || c.mono())
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_faint)
                        },
                    ))
                    .child(
                        text_spans(move || {
                            let t = c.get();
                            let known = k.known();
                            row.with_item(|l| tints(&t, &l.1, known.as_deref()))
                        })
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .padding_left(move || if crate::read(&pad.line_numbers) { 12.0 } else { PAD_X })
                        .padding_right(PAD_X)
                        .min_height(LINE)
                        .text_size(SIZE)
                        .line_height(LineHeight::Px(LINE))
                        .font_family(move || c.mono()),
                    )
            },
        ));
    let over = text_spans(move || {
        let t = c.get();
        let known = k2.known();
        k2.field.with_value(|text| inks(&t, text, known.as_deref()))
    })
    .named("system-prompt-editor-ink")
    .aria_hidden(true)
    .pass_through()
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .right(0.0)
    .padding_left(move || g1.gutter() + if g1.gutter() > 0.0 { 12.0 } else { PAD_X })
    .padding_right(PAD_X)
    .padding_top(PAD_Y)
    .text_size(SIZE)
    .line_height(LineHeight::Px(LINE))
    .font_family(move || c.mono());
    let area = text_input(&field)
        .multiline()
        .named("system-prompt-editor-textarea")
        .aria_label({
            let me = cx.me.clone();
            move || crate::read(&me.title)
        })
        .placeholder({
            let me = cx.me.clone();
            move || crate::read(&me.placeholder)
        })
        .placeholder_color(move || Some(c.get().fg_subtle))
        .selection_color(move || Some(c.get().accent.opacity(0.35)))
        .read_only(move || crate::read(&ro.read_only))
        .disabled(move || crate::read(&dis.disabled))
        .width(pct(100.0))
        .min_height(cx.me.min_height)
        .padding_left(move || g2.gutter() + if g2.gutter() > 0.0 { 12.0 } else { PAD_X })
        .padding_right(PAD_X)
        .padding_y(PAD_Y)
        .text_size(SIZE)
        .line_height(LineHeight::Px(LINE))
        .font_family(move || c.mono())
        .text_color(move || c.get().fg);
    let _ = g3;
    div()
        .named("system-prompt-editor-scroll")
        .max_height(cx.me.max_height)
        .min_height(cx.me.min_height)
        .overflow_y(Overflow::Scroll)
        .child(div().position(Position::Relative).child(behind).child(area).child(over))
}

/// The token meter, the save state and Save.
fn footer(cx: Cx) -> Div {
    let c = cx.c;
    let (t1, t2, t3, t4) = (cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let estimated = cx.me.count_tokens.is_none();
    let words = move || {
        let n = t1.tokens();
        let about = if estimated { "\u{2248}" } else { "" };
        match crate::read(&t1.me.token_budget) {
            Some(b) if n > b => format!(
                "{about}{} / {} tokens, {} over",
                group_digits(count(n)),
                group_digits(count(b)),
                group_digits(count(n.saturating_sub(b)))
            ),
            Some(b) => format!("{about}{} / {} tokens", group_digits(count(n)), group_digits(count(b))),
            None => format!("{about}{} tokens", group_digits(count(n))),
        }
    };
    // Ok, near (80% on) or over.
    let level = move || {
        let n = t2.tokens();
        crate::read(&t2.me.token_budget).map_or(0_u8, |b| {
            if n > b {
                2
            } else if n.saturating_mul(5) >= b.saturating_mul(4) {
                1
            } else {
                0
            }
        })
    };
    let ink = move |t: &ChatcnTokens, l: u8| match l {
        2 => t.status.red.fg,
        1 => t.status.amber.fg,
        _ => t.fg_subtle,
    };
    let (lv1, lv2) = (level.clone(), level);
    let share = move || {
        let n = t3.tokens();
        crate::read(&t3.me.token_budget).map_or(0.0, |b| {
            if b == 0 {
                1.0
            } else {
                // In thousandths, so the share stays exact and in range.
                let k = n.min(b).saturating_mul(1_000).checked_div(b).unwrap_or(1_000);
                f32::from(u16::try_from(k).unwrap_or(1_000)) / 1_000.0
            }
        })
    };
    let meter = div()
        .named("system-prompt-editor-meter")
        .role(Role::Meter)
        .aria_label("Tokens")
        .aria_value_range({
            let t = t4.clone();
            let words = words.clone();
            move || {
                let b = crate::read(&t.me.token_budget);
                ValueRange::default()
                    .min(0.0)
                    .max(b.map_or(0.0, |b| u32::try_from(b).map_or(f64::MAX, f64::from)))
                    .now(Some(u32::try_from(t.tokens()).map_or(f64::MAX, f64::from)))
                    .text(Some(words()))
            }
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(show(
            move || crate::read(&t4.me.token_budget).is_some(),
            move || {
                let (share, lv) = (share.clone(), lv1.clone());
                div()
                    .aria_hidden(true)
                    .width(48.0)
                    .height(4.0)
                    .radius(2.0)
                    .background(move || c.get().fill_active)
                    .child(
                        div()
                            .height(4.0)
                            .radius(2.0)
                            .width(move || pct(share() * 100.0))
                            .background(move || if lv() == 0 { c.get().fg } else { ink(&c.get(), lv()) }),
                    )
            },
        ))
        .child(
            text_bound(words)
                .named("system-prompt-editor-tokens")
                .aria_hidden(true)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || ink(&c.get(), lv2())),
        );
    let (s1, s2, s3, d1, d2, sv) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let said = cx;
    let state = dynamic_view(
        move || s1.state.get(),
        move |s: &SaveState| -> Element {
            let words = match s {
                SaveState::Idle => return div().into_element(),
                SaveState::Saving => "Saving".to_owned(),
                SaveState::Saved => "Saved".to_owned(),
                SaveState::Failed(m) => m.clone(),
            };
            let failed = matches!(s, SaveState::Failed(_));
            let glyph = match s {
                SaveState::Saving => shadcn::spinner().into_element(),
                SaveState::Saved => icon(Icon::Check).into_element(),
                _ => icon(Icon::CircleAlert).into_element(),
            };
            div()
                .named("system-prompt-editor-state")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .min_width(0.0)
                .icon_size(14.0)
                .text_size(12.0)
                .text_color(move || {
                    if failed {
                        c.get().status.red.fg
                    } else {
                        c.get().fg_subtle
                    }
                })
                .animation(motion::swap_in(0.9))
                .child(glyph)
                .child(gui::text(words).truncate(true).min_width(0.0))
                .into_element()
        },
    );
    let dirty_idle = move || s2.dirty() && !matches!(s2.state.get(), SaveState::Saving | SaveState::Failed(_));
    div()
        .named("system-prompt-editor-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .min_height(44.0)
        .padding_left(PAD_X)
        .padding_right(8.0)
        .padding_y(6.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(meter)
        .child(div().flex_grow(1.0))
        .child(state)
        .child(show(dirty_idle, move || {
            let d = d1.clone();
            div()
                .named("system-prompt-editor-unsaved")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(
                    gui::text("Unsaved changes")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(show(
                    {
                        let d = d.clone();
                        move || !d.locked()
                    },
                    move || {
                        let d = d.clone();
                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                            .named("system-prompt-editor-discard")
                            .child("Discard")
                            .on_click(move |_| d.field.set_text(d.saved.get_untracked()))
                    },
                ))
        }))
        .child(show(
            move || d2.me.on_save.is_some() && !crate::read(&d2.me.read_only),
            move || {
                let (sv, s3) = (sv.clone(), s3.clone());
                let primary = if cfg!(target_os = "macos") {
                    "\u{2318}S"
                } else {
                    "Ctrl S"
                };
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .named("system-prompt-editor-save")
                    .disabled(move || {
                        crate::read(&s3.me.disabled) || !s3.dirty() || s3.state.get() == SaveState::Saving
                    })
                    .child("Save")
                    .child(kbd().aria_hidden(true).child(primary))
                    .on_click(move |_| sv.save())
            },
        ))
        .child(announcer("system-prompt-editor-announce", move || {
            match said.state.get() {
                SaveState::Idle => String::new(),
                SaveState::Saving => "Saving".to_owned(),
                SaveState::Saved => "Saved".to_owned(),
                SaveState::Failed(m) => format!("Not saved: {m}"),
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_mark_variables_tags_and_unknown_names() {
        let known = vec!["plan".to_owned()];
        let r = runs("<role>Hi {{plan}} {{custmer}}</role>", Some(&known));
        let marks: Vec<(&str, Mark)> = r.iter().map(|(s, m)| (s.as_str(), *m)).collect();
        assert_eq!(
            marks,
            [
                ("<role>", Mark::Tag),
                ("Hi ", Mark::Plain),
                ("{{", Mark::Brace(true)),
                ("plan", Mark::Name(true)),
                ("}}", Mark::Brace(true)),
                (" ", Mark::Plain),
                ("{{", Mark::Brace(false)),
                ("custmer", Mark::Name(false)),
                ("}}", Mark::Brace(false)),
                ("</role>", Mark::Tag),
            ]
        );
        let all: String = r.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(all, "<role>Hi {{plan}} {{custmer}}</role>");
    }

    #[test]
    fn tags_need_a_name_and_a_close() {
        assert_eq!(tags("a < b, <1>, <x-y>, </rules>, <a b>"), [(12, 17), (19, 27)]);
    }
}
