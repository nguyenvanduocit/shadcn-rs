//! Rich prompt input: the composer whose text holds inline chips: `@` mentions, `/` commands and `{{variables}}`
//! filled with Tab. It is a [`prompt_input`] underneath, so every slot, key and control of it works unchanged
//! (Enter sends and never while an input method composes, Shift/Alt+Enter is a new line, Cmd/Ctrl+Enter sends,
//! Escape stops a reply, long pastes become files).
//!
//! gui's text input holds plain text and no inline elements, so a chip is an atomic range of that text (`@runs.ts`,
//! `/review`, `{{symptom}}`) kept beside it: the chip look is drawn behind those words in the text's own box, an edit
//! inside a range turns it back into text, Backspace or Delete next to one removes all of it, and the submitted
//! value serializes the ranges (`@src/server/runs.ts`) and lists the mentions, commands and unfilled variables.
//!
//! Keys besides the composer's: `@` and `/` open the menus at the caret (ArrowUp/ArrowDown, Ctrl+P/Ctrl+N move,
//! Enter/Tab pick, Escape closes and the menu stays closed for that trigger), Tab and Shift+Tab select the next or
//! previous variable (leaving the editor when there are none), Enter with unfilled variables selects the first and
//! says so, Cmd/Ctrl+Z and Shift+Cmd/Ctrl+Z undo and redo.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, Key, KeyEvent, Live, NamedKey, Role, Signal, TextField, div, span, text_spans};

use super::inline_chip::InlineChipKind;
use super::mention_menu::{
    MentionItem, MentionMenuHandle, MentionMenuProps, MenuSide, Trigger, mention_menu, trigger_at,
};
use super::prompt_input::{
    PromptEditor, PromptInputHandle, PromptInputProps, TextBox, prompt_input, prompt_input_submit,
};
use super::slash_menu::{SlashCommand, SlashMenuProps, slash_menu};
use crate::theme::use_chatcn;

/// What a chip range stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichChip {
    /// A mention.
    Mention(MentionItem),
    /// A command, by name.
    Command(String),
}

/// One run of the value, in order: to render a sent message with inline chips.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichSegment {
    /// Plain text.
    Text(String),
    /// A mention.
    Mention(MentionItem),
    /// A command, by name.
    Command(String),
    /// A variable still waiting for a value, by name.
    Variable(String),
}

/// A command as it was used: `/review 412` is `review` with args `412`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommandUse {
    /// Its name.
    pub name: String,
    /// The text after it on its line.
    pub args: String,
}

/// The value a rich composer holds and sends.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RichPromptValue {
    /// Model ready: mentions as `@value`, commands as `/name`, unfilled variables as `{{name}}`.
    pub text: String,
    /// The mentions, in order.
    pub mentions: Vec<MentionItem>,
    /// The commands, in order.
    pub commands: Vec<CommandUse>,
    /// The variables still waiting for a value.
    pub variables: Vec<String>,
    /// Ordered text and chips.
    pub segments: Vec<RichSegment>,
}

/// A chip: its byte range in the text and what it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Range {
    start: usize,
    end: usize,
    chip: RichChip,
}

/// The text and the chip ranges in it, kept as one value.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Doc {
    text: String,
    chips: Vec<Range>,
}

/// The name of a slot whose text between `{{` and `}}` is `inner`: what comes before a `:`, trimmed, if it is not
/// empty, holds no brace and the slot is on one line. The one rule of a slot's name for every template parser.
pub(crate) fn slot_name(inner: &str) -> Option<&str> {
    let name = inner.split(':').next().unwrap_or("").trim();
    (!name.is_empty() && !name.contains(['{', '}']) && !inner.contains('\n')).then_some(name)
}

/// The `{{name}}` ranges in `text`.
pub(crate) fn variables(text: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text.get(from..).and_then(|t| t.find("{{")) {
        let start = from.saturating_add(open);
        let Some(close) = text.get(start..).and_then(|t| t.find("}}")) else {
            break;
        };
        let end = start.saturating_add(close).saturating_add(2);
        let inner = text.get(start.saturating_add(2)..end.saturating_sub(2)).unwrap_or("");
        if let Some(name) = slot_name(inner).filter(|_| !inner.contains("{{")) {
            out.push((start, end, name.to_owned()));
            from = end;
        } else {
            // Not a slot: the next opener may start inside this one (`{{{name}}`).
            from = start.saturating_add(1);
        }
    }
    out
}

impl Doc {
    /// The chips moved through an edit by hand from `self.text` to `new`, whose range is not known: the one that
    /// ends at `caret` in `new` (a typed, pasted or deleted run always does), so typing `@file` before an `@file`
    /// chip inserts before it instead of into it. Without a caret, the longest common prefix wins.
    fn edited(&self, new: &str, caret: Option<usize>) -> Self {
        let (a, b) = (self.text.as_bytes(), new.as_bytes());
        // The common suffix first, kept at or after the caret; then the prefix in what is left.
        let mut s = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
        if let Some(c) = caret.filter(|c| *c <= b.len()) {
            s = s.min(b.len().saturating_sub(c));
        }
        let mut p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        if caret.is_none() {
            s = s.min(a.len().min(b.len()).saturating_sub(p));
        }
        p = p.min(a.len().saturating_sub(s)).min(b.len().saturating_sub(s));
        while !self.text.is_char_boundary(p) || !new.is_char_boundary(p) {
            p = p.saturating_sub(1);
        }
        while !self.text.is_char_boundary(a.len().saturating_sub(s)) || !new.is_char_boundary(b.len().saturating_sub(s))
        {
            s = s.saturating_sub(1);
        }
        self.through(p, a.len().saturating_sub(s), new.to_owned(), b.len().saturating_sub(s))
    }

    /// The chips moved through the known edit `[start, old_end)` → `[start, new_end)` that made `text`: one before
    /// stays, one after shifts by position, one the edit touched becomes text.
    fn through(&self, start: usize, old_end: usize, text: String, new_end: usize) -> Self {
        let chips = self
            .chips
            .iter()
            .filter_map(|c| {
                if c.end <= start {
                    Some(c.clone())
                } else if c.start >= old_end {
                    let shift = |x: usize| x.saturating_sub(old_end).saturating_add(new_end);
                    Some(Range {
                        start: shift(c.start),
                        end: shift(c.end),
                        chip: c.chip.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();
        Self { text, chips }
    }

    /// `[start, end)` replaced by `with`, and `chip` over the inserted text (less a trailing space) when given. The
    /// range is known: the chips move by it, never by a guess from the text.
    fn replaced(&self, start: usize, end: usize, with: &str, chip: Option<RichChip>) -> Self {
        let mut text = self.text.clone();
        if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return self.clone();
        }
        text.replace_range(start..end, with);
        let mut next = self.through(start, end, text, start.saturating_add(with.len()));
        if let Some(chip) = chip {
            next.chips.push(Range {
                start,
                end: start.saturating_add(with.trim_end().len()),
                chip,
            });
            next.chips.sort_by_key(|c| c.start);
        }
        next
    }

    /// The serialized value.
    fn value(&self) -> RichPromptValue {
        let mut v = RichPromptValue::default();
        let vars = variables(&self.text);
        let mut cuts: Vec<(usize, usize, RichSegment)> = self
            .chips
            .iter()
            .map(|c| {
                let seg = match &c.chip {
                    RichChip::Mention(m) => RichSegment::Mention(m.clone()),
                    RichChip::Command(n) => RichSegment::Command(n.clone()),
                };
                (c.start, c.end, seg)
            })
            .collect();
        for (s, e, name) in vars {
            if !cuts.iter().any(|(a, b, _)| s < *b && e > *a) {
                cuts.push((s, e, RichSegment::Variable(name)));
            }
        }
        cuts.sort_by_key(|c| c.0);
        let mut at = 0;
        for (s, e, seg) in cuts {
            if let Some(t) = self.text.get(at..s).filter(|t| !t.is_empty()) {
                v.text.push_str(t);
                v.segments.push(RichSegment::Text(t.to_owned()));
            }
            match &seg {
                RichSegment::Mention(m) => {
                    v.text.push('@');
                    v.text.push_str(m.inserted());
                    v.mentions.push(m.clone());
                }
                RichSegment::Command(n) => {
                    v.text.push('/');
                    v.text.push_str(n);
                    let rest = self.text.get(e..).unwrap_or("");
                    let args = rest.split('\n').next().unwrap_or("").trim().to_owned();
                    v.commands.push(CommandUse { name: n.clone(), args });
                }
                RichSegment::Variable(n) => {
                    v.text.push_str(self.text.get(s..e).unwrap_or(""));
                    v.variables.push(n.clone());
                }
                RichSegment::Text(_) => {}
            }
            v.segments.push(seg);
            at = e;
        }
        if let Some(t) = self.text.get(at..).filter(|t| !t.is_empty()) {
            v.text.push_str(t);
            v.segments.push(RichSegment::Text(t.to_owned()));
        }
        v
    }

    /// Every atomic range: chips and variables, in order.
    fn atoms(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = self.chips.iter().map(|c| (c.start, c.end)).collect();
        out.extend(variables(&self.text).into_iter().map(|(s, e, _)| (s, e)));
        out.sort_unstable();
        out
    }
}

/// What the rich composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct RichPromptInputProps {
    /// The composer underneath: status, disabled, variant, submit key, files, placeholder, label, `on_stop`.
    pub prompt: PromptInputProps,
    /// What `@` can mention (turns on the `@` menu): a value or a closure.
    pub mentions: Option<Value<Vec<MentionItem>>>,
    /// The caller searches: told every query, it answers by changing `mentions`, shown in its order.
    pub on_mention_query: Option<Callback<String>>,
    /// A search is running: the menu shows a searching row under the current results.
    pub mentions_loading: Value<bool>,
    /// Mention ids shown first while the query is empty.
    pub recent_mentions: Value<Vec<String>>,
    /// The `/` commands (turns on the `/` menu): a value or a closure.
    pub commands: Option<Value<Vec<SlashCommand>>>,
    /// Command names shown first.
    pub recent_commands: Value<Vec<String>>,
    /// Enter selects the first unfilled variable instead of sending.
    pub require_variables: bool,
    /// The side of the composer the menus open on.
    pub menu_side: MenuSide,
    /// The second line of the mention menu's no-matches state.
    pub mention_empty_hint: Option<String>,
    /// Called with the value on send.
    pub on_submit: Option<Callback<RichPromptValue>>,
    /// Hears every edit.
    pub on_value_change: Option<Callback<RichPromptValue>>,
    /// After a command is inserted, expanded or run.
    pub on_command_run: Option<Callback<SlashCommand>>,
    /// After a mention is inserted.
    pub on_mention_select: Option<Callback<MentionItem>>,
}

impl Default for RichPromptInputProps {
    fn default() -> Self {
        Self {
            prompt: PromptInputProps::default()
                .placeholder("Ask anything, @ to mention, / for commands\u{2026}".to_owned()),
            mentions: None,
            on_mention_query: None,
            mentions_loading: Value::Fixed(false),
            recent_mentions: Value::Fixed(Vec::new()),
            commands: None,
            recent_commands: Value::Fixed(Vec::new()),
            require_variables: true,
            menu_side: MenuSide::Auto,
            mention_empty_hint: None,
            on_submit: None,
            on_value_change: None,
            on_command_run: None,
            on_mention_select: None,
        }
    }
}

impl RichPromptInputProps {
    setters!(
        prompt: PromptInputProps,
        require_variables: bool,
        menu_side: MenuSide,
        mention_empty_hint: Option<String>,
    );

    /// Set [`mentions`](Self::mentions): a value or a closure.
    #[must_use]
    pub fn mentions<M>(mut self, mentions: impl IntoValue<Vec<MentionItem>, M>) -> Self {
        self.mentions = Some(mentions.into_value());
        self
    }

    /// Set [`on_mention_query`](Self::on_mention_query).
    #[must_use]
    pub fn on_mention_query(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_mention_query = Some(Callback::new(f));
        self
    }

    /// Set [`mentions_loading`](Self::mentions_loading): a value or a closure.
    #[must_use]
    pub fn mentions_loading<M>(mut self, loading: impl IntoValue<bool, M>) -> Self {
        self.mentions_loading = loading.into_value();
        self
    }

    /// Set [`recent_mentions`](Self::recent_mentions): a value or a closure.
    #[must_use]
    pub fn recent_mentions<M>(mut self, ids: impl IntoValue<Vec<String>, M>) -> Self {
        self.recent_mentions = ids.into_value();
        self
    }

    /// Set [`commands`](Self::commands): a value or a closure.
    #[must_use]
    pub fn commands<M>(mut self, commands: impl IntoValue<Vec<SlashCommand>, M>) -> Self {
        self.commands = Some(commands.into_value());
        self
    }

    /// Set [`recent_commands`](Self::recent_commands): a value or a closure.
    #[must_use]
    pub fn recent_commands<M>(mut self, names: impl IntoValue<Vec<String>, M>) -> Self {
        self.recent_commands = names.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(RichPromptValue) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_value_change`](Self::on_value_change).
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(RichPromptValue) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_command_run`](Self::on_command_run).
    #[must_use]
    pub fn on_command_run(mut self, f: impl Fn(SlashCommand) + 'static) -> Self {
        self.on_command_run = Some(Callback::new(f));
        self
    }

    /// Set [`on_mention_select`](Self::on_mention_select).
    #[must_use]
    pub fn on_mention_select(mut self, f: impl Fn(MentionItem) + 'static) -> Self {
        self.on_mention_select = Some(Callback::new(f));
        self
    }
}

/// A part built inside the composer.
type Part = Rc<dyn Fn() -> Element>;

/// A rich composer being built.
#[must_use]
pub struct RichPromptInput {
    props: RichPromptInputProps,
    default_value: String,
    tools: Option<Part>,
    actions: Option<Part>,
    attachments: Option<(Value<bool>, Part)>,
}

/// A rich composer.
pub fn rich_prompt_input(props: RichPromptInputProps) -> RichPromptInput {
    RichPromptInput {
        props,
        default_value: String::new(),
        tools: None,
        actions: None,
        attachments: None,
    }
}

impl RichPromptInput {
    /// The text it starts with; `{{name}}` in it are variables.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_value = text.into();
        self
    }

    /// The leading toolbar group.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }

    /// The trailing toolbar group; the send button by default.
    pub fn actions<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || part().into_element()));
        self
    }

    /// The attachment slot above the text, shown while `shown` holds.
    pub fn attachments<M, E: IntoElement>(
        mut self,
        shown: impl IntoValue<bool, M>,
        part: impl Fn() -> E + 'static,
    ) -> Self {
        self.attachments = Some((shown.into_value(), Rc::new(move || part().into_element())));
        self
    }
}

/// The rich editor's state, for custom tools inside it ([`use_rich_prompt_input`]).
#[derive(Clone, Copy)]
pub struct RichPromptInputHandle {
    field: TextField,
    doc: Signal<Doc>,
    history: Signal<(Vec<Doc>, usize)>,
    said: Signal<String>,
}

impl RichPromptInputHandle {
    /// The value now (tracked).
    #[must_use]
    pub fn value(&self) -> RichPromptValue {
        self.doc.with(Doc::value)
    }

    /// Focus the editor.
    pub fn focus(&self) {
        self.field.focus.focus();
    }

    /// Empty it.
    pub fn clear(&self) {
        self.set(Doc::default(), 0);
    }

    /// Replace the text (`{{name}}` are variables), the caret at its end.
    pub fn set_content(&self, text: impl Into<String>) {
        let text = text.into();
        let end = text.len();
        self.set(
            Doc {
                text,
                chips: Vec::new(),
            },
            end,
        );
    }

    /// Type `text` at the caret, over the selection.
    pub fn insert_text(&self, text: &str) {
        let (a, b) = self.field.edit.with_untracked(gui::TextEdit::selection);
        let doc = self.doc.get_untracked().replaced(a, b, text, None);
        self.set(doc, a.saturating_add(text.len()));
    }

    /// Put a mention chip at the caret.
    pub fn insert_mention(&self, item: MentionItem) {
        let (a, b) = self.field.edit.with_untracked(gui::TextEdit::selection);
        let shown = format!("@{} ", item.label);
        let doc = self
            .doc
            .get_untracked()
            .replaced(a, b, &shown, Some(RichChip::Mention(item)));
        self.set(doc, a.saturating_add(shown.len()));
    }

    /// Put `template` at the caret and select its first variable.
    pub fn insert_template(&self, template: &str) {
        let (a, b) = self.field.edit.with_untracked(gui::TextEdit::selection);
        let doc = self.doc.get_untracked().replaced(a, b, template, None);
        self.set(doc, a.saturating_add(template.len()));
        self.select_variable(a, true);
    }

    /// Open the `@` or `/` menu at the caret, as typing it does.
    pub fn open_menu(&self, trigger: char) {
        let caret = self.field.edit.with_untracked(|e| e.caret);
        let lead = self
            .doc
            .with_untracked(|d| d.text.get(..caret).and_then(|t| t.chars().next_back()));
        let typed = if lead.is_none_or(char::is_whitespace) {
            trigger.to_string()
        } else {
            format!(" {trigger}")
        };
        self.insert_text(&typed);
        self.focus();
    }

    /// Set the doc and the field's text as one edit, the caret at `caret`.
    fn set(&self, doc: Doc, caret: usize) {
        let text = doc.text.clone();
        self.doc.set(doc);
        self.field.edit.update(|e| {
            if e.text() != text {
                e.set_text(text);
            }
            e.place(caret, false);
        });
        self.remember();
    }

    /// Select the variable after `from` (`forward`) or before it; whether there was one.
    fn select_variable(&self, from: usize, forward: bool) -> bool {
        let vars = self.doc.with_untracked(|d| variables(&d.text));
        let found = if forward {
            vars.into_iter().find(|(s, _, _)| *s >= from)
        } else {
            vars.into_iter().rev().find(|(_, e, _)| *e <= from)
        };
        let Some((s, e, _)) = found else { return false };
        self.field.edit.update(|ed| {
            ed.place(s, false);
            ed.place(e, true);
        });
        true
    }

    /// Keep the doc as an undo step, if it changed.
    fn remember(&self) {
        let doc = self.doc.get_untracked();
        self.history.update(|(steps, at)| {
            if steps.get(*at) == Some(&doc) {
                return;
            }
            steps.truncate(at.saturating_add(1));
            steps.push(doc);
            if steps.len() > 200 {
                steps.remove(0);
            }
            *at = steps.len().saturating_sub(1);
        });
    }

    /// Step back (`back`) or forward through the history; whether it moved.
    fn undo(&self, back: bool) -> bool {
        let (steps, at) = self.history.get_untracked();
        let to = if back {
            at.checked_sub(1)
        } else {
            Some(at.saturating_add(1)).filter(|i| *i < steps.len())
        };
        let Some(doc) = to.and_then(|i| steps.get(i).cloned()) else {
            return false;
        };
        let end = doc.text.len();
        self.history.update(|(_, a)| *a = to.unwrap_or(*a));
        self.doc.set(doc.clone());
        self.field.edit.update(|e| {
            e.set_text(doc.text);
            e.place(end, false);
        });
        true
    }
}

/// A toolbar button that opens the `@` menu (`trigger` `'@'`) or the `/` menu at the caret.
#[must_use]
pub fn rich_prompt_input_menu_button(trigger: char) -> Element {
    let (glyph, label, name) = if trigger == '@' {
        (
            super::glyphs::at_sign(),
            "Mention a file, agent or person",
            "rich-prompt-input-mention",
        )
    } else {
        (gui::Icon::Slash, "Run a command", "rich-prompt-input-command")
    };
    let rich = use_rich_prompt_input();
    super::prompt_input::prompt_input_button(glyph, label)
        .named(name)
        .on_click(move || {
            if let Some(rich) = rich {
                rich.open_menu(trigger);
            }
        })
        .into_element()
}

/// The rich editor around the calling part, if any.
#[must_use]
pub fn use_rich_prompt_input() -> Option<RichPromptInputHandle> {
    gui::use_context::<RichPromptInputHandle>()
}

/// The open trigger at the caret: the later of `@` and `/`, when its menu is on.
fn open_trigger(field: TextField, mentions: bool, commands: bool) -> Option<Trigger> {
    field.edit.with(|e| {
        if e.has_selection() || e.preedit().is_some() {
            return None;
        }
        let at = trigger_at(e.text(), e.caret, '@').filter(|_| mentions);
        let slash = trigger_at(e.text(), e.caret, '/').filter(|_| commands);
        match (at, slash) {
            (Some(a), Some(s)) => Some(if a.start > s.start { a } else { s }),
            (a, s) => a.or(s),
        }
    })
}

impl IntoElement for RichPromptInput {
    #[expect(clippy::too_many_lines, reason = "one composer, wired in one place")]
    fn into_element(self) -> Element {
        let Self {
            props,
            default_value,
            tools,
            actions,
            attachments,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let field = TextField::new(default_value.clone());
            let first = Doc {
                text: default_value.clone(),
                chips: Vec::new(),
            };
            let doc = Signal::new(first.clone());
            let rich = RichPromptInputHandle {
                field,
                doc,
                history: Signal::new((vec![first], 0)),
                said: Signal::new(String::new()),
            };
            gui::provide(rich);
            // Every edit by hand: move the chips through it, and keep it as an undo step.
            gui::watch(
                move || field.text(),
                move |t, _| {
                    if doc.with_untracked(|d| d.text != *t) {
                        let caret = field.edit.with_untracked(|e| e.caret);
                        let next = doc.with_untracked(|d| d.edited(t, Some(caret)));
                        doc.set(next);
                        rich.said.set(String::new());
                    }
                    rich.remember();
                },
            );
            if let Some(f) = props.on_value_change.clone() {
                gui::watch(
                    move || doc.with(Doc::value),
                    move |v, _| {
                        let _ = f.call(v.clone());
                    },
                );
            }
            let has_mentions = props.mentions.is_some();
            let has_commands = props.commands.is_some();
            let mentions_menu = MentionMenuHandle::new();
            let commands_menu = MentionMenuHandle::new();
            let trigger = move || open_trigger(field, has_mentions, has_commands);
            // The trigger a menu was closed for with Escape: closed until that trigger ends or moves.
            let dismissed = super::mention_menu::trigger_dismissal(trigger);
            let open_on = move |ch: char| {
                trigger().is_some_and(|t| t.ch == ch && dismissed.get() != Some(t.start)) && field.focus.is_focused()
            };
            if let Some(f) = props.on_mention_query.clone() {
                gui::watch(
                    move || trigger().filter(|t| t.ch == '@').map(|t| t.query),
                    move |q, _| {
                        if let Some(q) = q {
                            let _ = f.call(q.clone());
                        }
                    },
                );
            }
            let source = Rc::new(props.clone());
            let pick_mention = {
                let source = Rc::clone(&source);
                move |item: MentionItem| {
                    let Some(t) = gui::untrack(trigger) else { return };
                    let end = t.start.saturating_add(1).saturating_add(t.query.len());
                    let shown = format!("@{} ", item.label);
                    let next =
                        doc.get_untracked()
                            .replaced(t.start, end, &shown, Some(RichChip::Mention(item.clone())));
                    rich.set(next, t.start.saturating_add(shown.len()));
                    if let Some(f) = &source.on_mention_select {
                        let _ = f.call(item);
                    }
                }
            };
            let pick_command = {
                let source = Rc::clone(&source);
                move |cmd: SlashCommand| {
                    let Some(t) = gui::untrack(trigger) else { return };
                    let end = t.start.saturating_add(1).saturating_add(t.query.len());
                    let now = doc.get_untracked();
                    if cmd.immediate {
                        rich.set(now.replaced(t.start, end, "", None), t.start);
                    } else if let Some(template) = &cmd.template {
                        rich.set(
                            now.replaced(t.start, end, template, None),
                            t.start.saturating_add(template.len()),
                        );
                        rich.select_variable(t.start, true);
                    } else {
                        let shown = format!("/{} ", cmd.name);
                        let next = now.replaced(t.start, end, &shown, Some(RichChip::Command(cmd.name.clone())));
                        rich.set(next, t.start.saturating_add(shown.len()));
                    }
                    if let Some(f) = &source.on_command_run {
                        let _ = f.call(cmd);
                    }
                }
            };
            let close = move |_: bool| dismissed.set(gui::untrack(trigger).map(|t| t.start));
            let query_of =
                move |ch: char| move || trigger().filter(|t| t.ch == ch).map(|t| t.query).unwrap_or_default();
            let mention_part = props.mentions.clone().map(|items| {
                mention_menu(
                    MentionMenuProps::default()
                        .items(move || crate::read(&items))
                        .query(query_of('@'))
                        .open(move || open_on('@'))
                        .recent({
                            let r = props.recent_mentions.clone();
                            move || crate::read(&r)
                        })
                        .loading({
                            let l = props.mentions_loading.clone();
                            move || crate::read(&l)
                        })
                        .filter(props.on_mention_query.is_none())
                        .empty_hint(props.mention_empty_hint.clone())
                        .anchored(true)
                        .side(props.menu_side)
                        .handle(Some(mentions_menu))
                        .on_select(pick_mention)
                        .on_open_change(close),
                )
            });
            let command_part = props.commands.clone().map(|cmds| {
                slash_menu(
                    SlashMenuProps::default()
                        .commands(move || crate::read(&cmds))
                        .query(query_of('/'))
                        .open(move || open_on('/'))
                        .recent({
                            let r = props.recent_commands.clone();
                            move || crate::read(&r)
                        })
                        .anchored(true)
                        .side(props.menu_side)
                        .handle(Some(commands_menu))
                        .on_select(pick_command)
                        .on_open_change(close),
                )
            });
            let menus = Rc::new((mention_part, command_part));
            let require = props.require_variables;
            let keys = move |_: &PromptInputHandle, ev: &KeyEvent| {
                if mentions_menu.key(ev) || commands_menu.key(ev) {
                    return true;
                }
                rich_key(rich, require, ev)
            };
            let submit_to = props.on_submit.clone();
            let prompt = props.prompt.clone().clear_on_submit(false).on_submit(move |_| {
                let v = doc.with_untracked(Doc::value);
                if require && !v.variables.is_empty() {
                    block(rich);
                    return;
                }
                if let Some(f) = &submit_to {
                    let _ = f.call(v);
                }
                rich.clear();
            });
            let open_list = move || {
                if mentions_menu.is_open() {
                    Some(mentions_menu)
                } else if commands_menu.is_open() {
                    Some(commands_menu)
                } else {
                    None
                }
            };
            let editor = PromptEditor::default()
                .field(field)
                .keys(keys)
                .area(move |_, area| {
                    area.aria_auto_complete(gui::AutoComplete::List)
                        .aria_expanded(move || Some(open_list().is_some()))
                        .controls(move || {
                            open_list()
                                .map(|h| h.list_node())
                                .into_iter()
                                .collect::<Vec<gui::NodeRef>>()
                        })
                        .active_descendant(move || open_list().and_then(|h| h.active_node()))
                        .aria_description(move || chips_said(&doc.with(Doc::value)))
                })
                .behind(move |b| chip_marks(c, doc, b))
                .over(move |b| {
                    let menus = Rc::clone(&menus);
                    div()
                        .position(Position::Relative)
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .child(argument_hint(c, doc, field, source.clone(), b))
                        .when_some(menus.0.clone(), |d, m| d.child(m))
                        .when_some(menus.1.clone(), |d, m| d.child(m))
                });
            let p = prompt_input(prompt)
                .default_value(default_value.clone())
                .editor(editor)
                .actions(move || actions.as_ref().map_or_else(prompt_input_submit, |f| f()));
            let p = match &tools {
                Some(t) => {
                    let t = Rc::clone(t);
                    p.tools(move || t())
                }
                None => p,
            };
            let p = match &attachments {
                Some((shown, part)) => {
                    let part = Rc::clone(part);
                    let shown = shown.clone();
                    p.attachments(move || crate::read(&shown), move || part())
                }
                None => p,
            };
            div()
                .named("rich-prompt-input")
                .position(Position::Relative)
                .width(pct(100.0))
                .min_width(0.0)
                .child(p)
                .child(
                    gui::text_bound(move || rich.said.get())
                        .named("rich-prompt-input-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .text_size(12.0)
                        .padding_x(4.0)
                        .padding_top(move || if rich.said.with(String::is_empty) { 0.0 } else { 6.0 })
                        .text_color(move || c.get().fg_muted),
                )
        })
        .into_element()
    }
}

/// What the reader hears of the chips in the text: "File: runs.ts, Command: /review".
fn chips_said(v: &RichPromptValue) -> String {
    v.segments
        .iter()
        .filter_map(|s| match s {
            RichSegment::Mention(m) => Some(m.kind.spoken(&m.label)),
            RichSegment::Command(n) => Some(InlineChipKind::Command.spoken(n)),
            RichSegment::Variable(n) => Some(InlineChipKind::Variable.spoken(n)),
            RichSegment::Text(_) => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A blocked send: the first unfilled variable selected, and said.
fn block(rich: RichPromptInputHandle) {
    let names = rich.doc.with_untracked(|d| variables(&d.text));
    if let Some((_, _, name)) = names.first() {
        rich.select_variable(0, true);
        rich.focus();
        rich.said.set(format!(
            "Fill {name} before sending. Tab moves between the {} variable{}.",
            names.len(),
            if names.len() == 1 { "" } else { "s" }
        ));
    }
}

/// The editor's own keys: Tab between variables, Enter blocked by unfilled ones, a chip removed whole, undo.
fn rich_key(rich: RichPromptInputHandle, require: bool, ev: &KeyEvent) -> bool {
    let m = ev.modifiers;
    let (a, b) = rich.field.edit.with_untracked(gui::TextEdit::selection);
    if ev.is(NamedKey::Tab) && !m.primary() && !m.alt {
        return if m.shift {
            rich.select_variable(a, false)
        } else {
            rich.select_variable(b, true)
        };
    }
    if ev.is(NamedKey::Enter) && !m.shift && !m.alt && require {
        let blocked = rich.doc.with_untracked(|d| !variables(&d.text).is_empty());
        if blocked {
            block(rich);
            return true;
        }
        return false;
    }
    if (ev.is(NamedKey::Backspace) || ev.is(NamedKey::Delete)) && a == b && !m.primary() && !m.alt {
        let back = ev.is(NamedKey::Backspace);
        let atom = rich
            .doc
            .with_untracked(Doc::atoms)
            .into_iter()
            .find(|(s, e)| if back { *e == a } else { *s == a });
        if let Some((s, e)) = atom {
            let next = rich.doc.get_untracked().replaced(s, e, "", None);
            rich.set(next, s);
            return true;
        }
        return false;
    }
    if let Key::Character(ch) = &ev.key
        && m.primary()
        && ch.eq_ignore_ascii_case("z")
    {
        return rich.undo(!m.shift);
    }
    false
}

/// The chip look behind the chip words, in the text's own box: the same text, transparent, chips filled.
fn chip_marks(c: crate::theme::ChatcnHandle, doc: Signal<Doc>, b: TextBox) -> Element {
    text_spans(move || {
        let t = c.get();
        doc.with(|d| {
            let mut atoms: Vec<(usize, usize, bool)> = d.chips.iter().map(|r| (r.start, r.end, false)).collect();
            atoms.extend(variables(&d.text).into_iter().map(|(s, e, _)| (s, e, true)));
            atoms.sort_unstable();
            let mut out = Vec::new();
            let mut at = 0;
            for (s, e, var) in atoms {
                if s < at {
                    continue;
                }
                out.push(span(d.text.get(at..s).unwrap_or("").to_owned()).text_color(gui::Color::TRANSPARENT));
                let chip = span(d.text.get(s..e).unwrap_or("").to_owned()).text_color(gui::Color::TRANSPARENT);
                out.push(if var {
                    chip.background(t.fill_hover)
                } else {
                    chip.background(t.fill)
                });
                at = e;
            }
            out.push(span(d.text.get(at..).unwrap_or("").to_owned()).text_color(gui::Color::TRANSPARENT));
            out
        })
    })
    .named("rich-prompt-input-chips")
    .aria_hidden(true)
    .padding_x(b.pad_x)
    .padding_top(b.pad_top)
    .text_size(b.size)
    .line_height(LineHeight::Px(b.line))
    .into_element()
}

/// The ghost argument hint after a command the caret just passed: `/review <pr-number>`, hidden from readers.
fn argument_hint(
    c: crate::theme::ChatcnHandle,
    doc: Signal<Doc>,
    field: TextField,
    props: Rc<RichPromptInputProps>,
    b: TextBox,
) -> Element {
    let hint = move || -> Option<(String, String)> {
        let d = doc.get();
        let last = d.chips.last()?;
        let RichChip::Command(name) = &last.chip else {
            return None;
        };
        let rest = d.text.get(last.end..)?;
        if !rest.trim().is_empty() || field.edit.with(|e| e.caret) < last.end {
            return None;
        }
        let cmds = crate::read(props.commands.as_ref()?);
        let hint = cmds.into_iter().find(|c| c.name == *name)?.argument_hint?;
        let before = d.text.clone();
        let pad = if before.ends_with(' ') { "" } else { " " };
        Some((before, format!("{pad}{hint}")))
    };
    let shown = hint.clone();
    div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .child(show(
            move || shown().is_some(),
            move || {
                let hint = hint.clone();
                text_spans(move || {
                    let t = c.get();
                    let (before, ghost) = hint().unwrap_or_default();
                    vec![
                        span(before).text_color(gui::Color::TRANSPARENT),
                        span(ghost).text_color(t.fg_subtle),
                    ]
                })
                .named("slash-argument-hint")
                .aria_hidden(true)
                .padding_x(b.pad_x)
                .padding_top(b.pad_top)
                .text_size(b.size)
                .line_height(LineHeight::Px(b.line))
            },
        ))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_moves_chips_after_it_and_turns_a_touched_chip_into_text() {
        let doc = Doc::default().replaced(0, 0, "@runs.ts ", Some(RichChip::Command("x".to_owned())));
        assert_eq!(doc.chips.first().map(|c| (c.start, c.end)), Some((0, 8)));
        let moved = doc.edited("Ask @runs.ts ", Some(4));
        assert_eq!(moved.chips.first().map(|c| (c.start, c.end)), Some((4, 12)));
        let touched = moved.edited("Ask @run.ts ", Some(8));
        assert!(touched.chips.is_empty());
    }

    #[test]
    fn a_known_range_moves_an_equal_chip_after_it_instead_of_matching_text() {
        let file = |id: &str| RichChip::Mention(MentionItem::new(id, super::super::InlineChipKind::File, "file"));
        let doc = Doc::default().replaced(0, 0, "@file ", Some(file("old")));
        let doc = doc.replaced(0, 0, "@file ", Some(file("new")));
        let order: Vec<(usize, usize, RichChip)> = doc.chips.iter().map(|c| (c.start, c.end, c.chip.clone())).collect();
        assert_eq!(order, [(0, 5, file("new")), (6, 11, file("old"))]);
    }

    #[test]
    fn typing_before_an_equal_chip_ends_at_the_caret_and_keeps_the_chip() {
        let chip = RichChip::Command("x".to_owned());
        let doc = Doc::default().replaced(0, 0, "@a ", Some(chip));
        // `@` typed at 0: the text alone reads it as typed inside the chip; the caret (1) says before it.
        let typed = doc.edited("@@a ", Some(1));
        assert_eq!(typed.chips.first().map(|c| (c.start, c.end)), Some((1, 3)));
        // A deletion ends at the caret too: Backspace at 1 removes the `@` before the chip.
        let back = typed.edited("@a ", Some(0));
        assert_eq!(back.chips.first().map(|c| (c.start, c.end)), Some((0, 2)));
    }

    #[test]
    fn the_value_serializes_mentions_commands_and_unfilled_variables() {
        let item = MentionItem::new("f", InlineChipKind::File, "runs.ts").value(Some("src/server/runs.ts".to_owned()));
        let doc = Doc::default()
            .replaced(0, 0, "/review ", Some(RichChip::Command("review".to_owned())))
            .replaced(8, 8, "412 in @runs.ts ", None);
        let doc = doc.replaced(15, 24, "@runs.ts ", Some(RichChip::Mention(item)));
        let doc = doc.replaced(doc.text.len(), doc.text.len(), "for {{symptom}}", None);
        let v = doc.value();
        assert_eq!(v.text, "/review 412 in @src/server/runs.ts for {{symptom}}");
        assert_eq!(
            v.commands,
            [CommandUse {
                name: "review".to_owned(),
                args: "412 in @runs.ts for {{symptom}}".to_owned()
            }]
        );
        assert_eq!(v.variables, ["symptom"]);
        assert_eq!(v.mentions.len(), 1);
    }
}
