//! Questionnaire (`ui/questionnaire`): questions asked one at a time, each
//! answered by choosing (one, or several) or by typing, with previous, skip,
//! next and submit, progress, validation and keyboard shortcuts.
//!
//! Vue registers items and answers as they mount; here the questions are
//! declared up front ([`QuestionnaireItem`], Vue's `items` prop) and their
//! answers live in the [`questionnaire`](fn@crate::questionnaire) instance, which its parts read (a
//! [`Questionnaire`] is what they and its callbacks see). The open question
//! is its own or the caller's (`v-model:item`). The rules (status,
//! validity, what is submitted) are pure functions on [`ItemAnswer`].

use std::fmt;
use std::rc::Rc;

use gui::Properties;
use gui::prelude::*;
use gui::style::Align;
use gui::{
    Bind, Callback, ComponentElement, Div, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Signal, Text,
    TextField, div, icon, provide, text,
};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::focus::{StateLook, destructive_ring};
use crate::input::input;
use std::panic::Location;

use primitives::context::use_root_at;

use crate::theme::{ColorRole, theme};

/// Which keys pick a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QuestionnaireShortcuts {
    /// A to Z.
    Letters,
    /// 1 to 9.
    Numbers,
}

impl QuestionnaireShortcuts {
    /// The key of the `index`th choice, if there is one.
    fn key(self, index: usize) -> Option<char> {
        let index = u8::try_from(index).ok()?;
        match self {
            Self::Letters => (index < 26).then(|| char::from(b'A'.saturating_add(index))),
            Self::Numbers => (index < 9).then(|| char::from(b'1'.saturating_add(index))),
        }
    }

    /// The choice a typed key picks.
    fn index(self, typed: char) -> Option<usize> {
        let typed = typed.to_ascii_uppercase();
        (0..26).find(|&i| self.key(i) == Some(typed))
    }
}

/// One question: its name (what the answer is submitted under), its choice
/// values in order, and how it is answered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuestionnaireItem {
    /// Stable question identifier used by answers and navigation.
    pub name: String,
    /// Choice labels in their display order.
    pub choices: Vec<String>,
    /// Must be answered before moving on; cannot be skipped.
    pub required: bool,
    /// Choices are checkboxes and every checked one is kept.
    pub multiple: bool,
    /// A text box after the choices for an answer of one's own.
    pub input: bool,
    /// Left out of the questionnaire until enabled (Vue's `disabled`).
    pub disabled: bool,
    /// The choices checked when it opens and after a reset (`default-checked`).
    pub checked: Vec<String>,
    /// The words in its text box when it opens and after a reset (`default-value`).
    pub default_value: String,
}

impl QuestionnaireItem {
    setters!(const
        input: bool,
    );
    setters!(
        name: String,
        choices: Vec<String>,
    );
}

impl QuestionnaireItem {
    /// Define a question with a stable name and a list of offered answers.
    #[must_use]
    pub fn new(name: impl Into<String>, choices: &[&str]) -> Self {
        Self {
            name: name.into(),
            choices: choices.iter().map(|&c| c.to_owned()).collect(),
            required: false,
            multiple: false,
            input: false,
            disabled: false,
            checked: Vec::new(),
            default_value: String::new(),
        }
    }

    /// Require an answer before the question can be completed.
    #[must_use]
    pub const fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Permit selecting more than one offered answer.
    #[must_use]
    pub const fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Allow a free-text answer alongside the listed choices.
    #[must_use]
    pub fn with_input(self) -> Self {
        Self { input: true, ..self }
    }

    /// Exclude this question from interaction.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Check `values` from the start (`default-checked` on those choices).
    #[must_use]
    pub fn checked(self, values: &[&str]) -> Self {
        Self {
            checked: values.iter().map(|&v| v.to_owned()).collect(),
            ..self
        }
    }

    /// A text box holding `words` from the start (`default-value`).
    #[must_use]
    pub fn default_value(self, words: impl Into<String>) -> Self {
        Self {
            input: true,
            default_value: words.into(),
            ..self
        }
    }
}

/// Where a question stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionnaireStatus {
    /// The question has no recorded answer or skip.
    Unanswered,
    /// The question has a recorded answer.
    Answered,
    /// The user explicitly skipped this question.
    Skipped,
}

/// A question's answer as submitted: its checked choice values, then the
/// typed answer when it counts.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuestionnaireAnswer {
    /// Name of the question this answer belongs to.
    pub name: String,
    /// Chosen or entered answer values for that question.
    pub values: Vec<String>,
}

/// What the user did on one question. The text box's words live in its
/// `TextField`; they count as the answer once they differ from `baseline`,
/// the words there when a single choice was last picked or the question
/// skipped (typing then replaces that choice, as Vue's one selected answer does).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemAnswer {
    chosen: Vec<String>,
    baseline: String,
    skipped: bool,
    /// Moving on was tried: show what is missing.
    attempted: bool,
    /// Marked invalid from outside (Vue's `invalid` prop), after the
    /// caller's own validation.
    flagged: bool,
}

impl ItemAnswer {
    /// The answer an item opens with: its default-checked choices.
    fn initial(item: &QuestionnaireItem) -> Self {
        Self {
            chosen: item.checked.clone(),
            ..Self::default()
        }
    }

    fn typed(&self, item: &QuestionnaireItem, words: &str) -> bool {
        item.input && !words.trim().is_empty() && words != self.baseline
    }

    fn checked(&self, item: &QuestionnaireItem, words: &str, value: &str) -> bool {
        self.chosen.iter().any(|c| c == value) && (item.multiple || !self.typed(item, words))
    }

    fn status(&self, item: &QuestionnaireItem, words: &str) -> QuestionnaireStatus {
        let answered = self.typed(item, words) || item.choices.iter().any(|v| self.checked(item, words, v));
        if answered {
            QuestionnaireStatus::Answered
        } else if self.skipped {
            QuestionnaireStatus::Skipped
        } else {
            QuestionnaireStatus::Unanswered
        }
    }

    /// Vue's `valid`: a disabled item always is, an optional one skipped is,
    /// and otherwise it needs an answer and no outside flag.
    fn valid(&self, item: &QuestionnaireItem, words: &str, disabled: bool) -> bool {
        disabled
            || match self.status(item, words) {
                QuestionnaireStatus::Answered => !self.flagged,
                QuestionnaireStatus::Skipped => !item.required,
                QuestionnaireStatus::Unanswered => false,
            }
    }

    fn invalid(&self, item: &QuestionnaireItem, words: &str, disabled: bool) -> bool {
        let skipped_on_purpose = self.status(item, words) == QuestionnaireStatus::Skipped && !item.required;
        !disabled && !skipped_on_purpose && (self.flagged || (self.attempted && !self.valid(item, words, disabled)))
    }

    fn choose(self, item: &QuestionnaireItem, words: &str, value: &str) -> Self {
        let chosen = if item.multiple {
            if self.chosen.iter().any(|c| c == value) {
                self.chosen.into_iter().filter(|c| c != value).collect()
            } else {
                let mut chosen = self.chosen;
                chosen.push(value.to_owned());
                chosen
            }
        } else {
            vec![value.to_owned()]
        };
        let baseline = if item.multiple { self.baseline } else { words.to_owned() };
        Self {
            chosen,
            baseline,
            skipped: false,
            ..self
        }
    }

    fn skip(self, words: &str) -> Self {
        Self {
            chosen: Vec::new(),
            baseline: words.to_owned(),
            skipped: true,
            ..self
        }
    }

    fn attempt(self) -> Self {
        Self {
            attempted: true,
            ..self
        }
    }

    fn flag(self, flagged: bool) -> Self {
        Self { flagged, ..self }
    }

    fn values(&self, item: &QuestionnaireItem, words: &str) -> Vec<String> {
        let mut values: Vec<String> = item
            .choices
            .iter()
            .filter(|v| self.checked(item, words, v))
            .cloned()
            .collect();
        if self.typed(item, words) {
            values.push(words.trim().to_owned());
        }
        values
    }
}

/// What [`questionnaire`] is given: Vue's `items`, `default-item` and
/// `v-model:item` (one [`Bind`]), `shortcuts`, `@submit`, `@reset` and each
/// choice's `@change`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct QuestionnaireProps {
    /// Questions in presentation order.
    pub items: Vec<QuestionnaireItem>,
    /// The open question's name: `default-item`, or `v-model:item`.
    pub item: Bind<String>,
    /// Keyboard shortcuts for this questionnaire.
    pub shortcuts: Option<gui::Derive<(), Option<QuestionnaireShortcuts>>>,
    /// Called with the completed answers.
    pub on_submit: Option<Callback<(Questionnaire, Vec<QuestionnaireAnswer>)>>,
    /// Called when a question changes.
    pub on_change: Option<Callback<(Questionnaire, String, String)>>,
    /// Called after resetting the answers.
    pub on_reset: Option<Callback<Questionnaire>>,
}

impl QuestionnaireProps {
    /// Creates the configuration for the supplied items.
    #[must_use]
    pub fn new(items: Vec<QuestionnaireItem>) -> Self {
        Self {
            items,
            item: Bind::default_value(String::new()),
            shortcuts: None,
            on_submit: None,
            on_change: None,
            on_reset: None,
        }
    }
    setters!(
        items: Vec<QuestionnaireItem>,
        item: Bind<String>,
        shortcuts: Option<gui::Derive<(), Option<QuestionnaireShortcuts>>>,
        on_submit: Option<Callback<(Questionnaire, Vec<QuestionnaireAnswer>)>>,
        on_change: Option<Callback<(Questionnaire, String, String)>>,
        on_reset: Option<Callback<Questionnaire>>,
    );
}

/// A questionnaire's state and commands, as its parts (and its callbacks)
/// see it. It is the [`questionnaire`] instance's: made in its setup, it
/// lives while the questionnaire is mounted.
#[derive(Clone)]
pub struct Questionnaire {
    props: Rc<QuestionnaireProps>,
    items: Rc<[QuestionnaireItem]>,
    /// The open question's name (`v-model:item`); a name that is not an
    /// enabled question's opens `start`.
    item: gui::component::once::UseModel<String>,
    /// The question it opens on, and goes back to on reset (Vue's
    /// `getInitialItemName`).
    start: usize,
    answers: Signal<Vec<ItemAnswer>>,
    /// Which items are left out (Vue's `disabled` on an item definition).
    disabled: Signal<Vec<bool>>,
    /// One per question; only those with `input` show theirs.
    fields: Rc<[TextField]>,
    /// Each question's choices, to move between them with the arrow keys.
    choice_focus: Rc<[Vec<FocusHandle>]>,
}

impl fmt::Debug for Questionnaire {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Questionnaire").finish_non_exhaustive()
    }
}

impl PartialEq for Questionnaire {
    fn eq(&self, other: &Self) -> bool {
        self.answers == other.answers
    }
}

impl Questionnaire {
    /// Made in the questionnaire's setup from its props.
    fn new(mut props: QuestionnaireProps) -> Self {
        let items = std::mem::take(&mut props.items);
        let disabled: Vec<bool> = items.iter().map(|i| i.disabled).collect();
        let item = gui::component::once::use_model(props.item.clone());
        let start = opening(&items, &disabled, item.get_untracked().as_deref());
        let answers = items.iter().map(ItemAnswer::initial).collect();
        let fields = items.iter().map(|i| TextField::new(i.default_value.clone())).collect();
        let choice_focus = items
            .iter()
            .map(|i| i.choices.iter().map(|_| FocusHandle::new()).collect())
            .collect();
        Self {
            props: Rc::new(props),
            items: items.into(),
            item,
            start,
            answers: Signal::labeled("questionnaire answers", answers),
            disabled: Signal::labeled("questionnaire disabled items", disabled),
            fields,
            choice_focus,
        }
    }

    fn index(&self, name: &str) -> Option<usize> {
        if self.answers.is_alive() {
            self.items.iter().position(|i| i.name == name)
        } else {
            None
        }
    }

    fn shortcuts(&self) -> Option<QuestionnaireShortcuts> {
        self.props.shortcuts.as_ref().and_then(|f| f.call(()))
    }

    /// The open item's index.
    fn active(&self) -> usize {
        self.item
            .with(|name| self.index(name))
            .flatten()
            .filter(|&i| !self.is_disabled(i))
            .unwrap_or(self.start)
    }

    fn words(&self, i: usize) -> String {
        self.fields.get(i).map(TextField::text).unwrap_or_default()
    }

    fn answer(&self, i: usize) -> ItemAnswer {
        self.answers.with(|a| a.get(i).cloned()).unwrap_or_default()
    }

    fn set_answer(&self, i: usize, f: impl FnOnce(ItemAnswer) -> ItemAnswer) {
        self.answers.update(|all| {
            if let Some(a) = all.get_mut(i) {
                *a = f(std::mem::take(a));
            }
        });
    }

    fn is_disabled(&self, i: usize) -> bool {
        self.disabled.with(|d| d.get(i).copied()).unwrap_or(true)
    }

    /// The items taking part, in order.
    fn enabled(&self) -> Vec<usize> {
        if !self.answers.is_alive() {
            return Vec::new();
        }
        let disabled = self.disabled.get();
        (0..self.items.len())
            .filter(|&i| !disabled.get(i).copied().unwrap_or(true))
            .collect()
    }

    /// The open item's place among the enabled ones.
    fn position(&self) -> Option<usize> {
        if !self.answers.is_alive() {
            return None;
        }
        let active = self.active();
        self.enabled().iter().position(|&i| i == active)
    }

    /// How many questions take part.
    #[must_use]
    pub fn total(&self) -> usize {
        self.enabled().len()
    }

    /// The open question's place, from 1 (0 when none is open).
    #[must_use]
    pub fn current(&self) -> usize {
        self.position().map_or(0, |p| p.saturating_add(1))
    }

    fn first(&self) -> bool {
        self.total() > 0 && self.position() == Some(0)
    }

    fn last(&self) -> bool {
        self.total() > 0 && self.current() == self.total()
    }

    fn active_item(&self) -> Option<&QuestionnaireItem> {
        self.answers.is_alive().then(|| self.items.get(self.active())).flatten()
    }

    /// The open question's name (`v-model:item`).
    #[must_use]
    pub fn item(&self) -> Option<String> {
        self.active_item().map(|i| i.name.clone())
    }

    /// Open question `name` (`v-model:item`), when it takes part.
    pub fn set_item(&self, name: &str) {
        if let Some(i) = self.index(name).filter(|&i| !self.is_disabled(i)) {
            self.open(i);
        }
    }

    /// Leave question `name` out, or bring it back (`:disabled`).
    pub fn set_disabled(&self, name: &str, disabled: bool) {
        let Some(i) = self.index(name) else { return };
        if self.is_disabled(i) == disabled {
            return;
        }
        self.disabled.update(|all| {
            if let Some(d) = all.get_mut(i) {
                *d = disabled;
            }
        });
    }

    /// Mark question `name` invalid from outside, or clear it (`:invalid`).
    pub fn set_invalid(&self, name: &str, invalid: bool) {
        if let Some(i) = self.index(name) {
            self.set_answer(i, |a| a.flag(invalid));
        }
    }

    /// Look up a question's answer state by name, returning `None` for an unknown question.
    #[must_use]
    pub fn status(&self, name: &str) -> Option<QuestionnaireStatus> {
        let i = self.index(name)?;
        Some(self.answer(i).status(self.items.get(i)?, &self.words(i)))
    }

    /// The open question's status (the actions' `data-status`).
    #[must_use]
    pub fn active_status(&self) -> Option<QuestionnaireStatus> {
        self.item().and_then(|name| self.status(&name))
    }

    fn valid(&self, i: usize) -> bool {
        let disabled = self.is_disabled(i);
        self.items
            .get(i)
            .is_some_and(|item| self.answer(i).valid(item, &self.words(i), disabled))
    }

    fn invalid(&self, i: usize) -> bool {
        let disabled = self.is_disabled(i);
        self.items
            .get(i)
            .is_some_and(|item| self.answer(i).invalid(item, &self.words(i), disabled))
    }

    /// Show question `i` and move focus into it (Vue focuses its fieldset),
    /// so the questionnaire's keys keep working.
    fn open(&self, i: usize) {
        if let Some(item) = self.items.get(i) {
            self.item.set(item.name.clone());
        }
        if let Some(first) = self.choice_focus.get(i).and_then(|f| f.first()) {
            first.focus();
        }
    }

    /// Open the enabled question at `place` in the order.
    fn open_at(&self, place: usize) {
        if let Some(&i) = self.enabled().get(place) {
            self.open(i);
        }
    }

    /// Check or uncheck a choice of `name`.
    pub fn choose(&self, name: &str, value: &str) {
        let Some(i) = self.index(name) else { return };
        let Some(item) = self.items.get(i) else {
            return;
        };
        let words = self.words(i);
        self.set_answer(i, |a| a.choose(item, &words, value));
        if let Some(f) = &self.props.on_change {
            f.call((self.clone(), name.to_owned(), value.to_owned()));
        }
    }

    /// Back one question.
    pub fn previous(&self) {
        if let Some(p) = self.position().and_then(|p| p.checked_sub(1)) {
            self.open_at(p);
        }
    }

    /// On to the next question, once this one is answered (or may be skipped).
    pub fn next(&self) {
        let Some(p) = self.position() else {
            return;
        };
        if self.last() {
            return;
        }
        let i = self.active();
        if self.valid(i) {
            self.open_at(p.saturating_add(1));
        } else {
            self.set_answer(i, ItemAnswer::attempt);
        }
    }

    /// Skip an optional question; on the last one, submit.
    pub fn skip(&self) {
        if !self.answers.is_alive() {
            return;
        }
        let i = self.active();
        if self.items.get(i).is_none_or(|item| item.required) {
            return;
        }
        let words = self.words(i);
        self.set_answer(i, |a| a.skip(&words));
        if self.last() {
            self.submit();
        } else if let Some(p) = self.position() {
            self.open_at(p.saturating_add(1));
        }
    }

    /// Next, or submit on the last question (Enter, ⌘/Ctrl+Enter).
    pub fn confirm(&self) {
        if !self.answers.is_alive() {
            return;
        }
        let i = self.active();
        if !self.valid(i) {
            self.set_answer(i, ItemAnswer::attempt);
        } else if self.last() {
            self.submit();
        } else {
            self.next();
        }
    }

    /// Hand every answer to `on_submit`, or open the first question that
    /// still needs one. Items left out submit nothing, as a disabled
    /// fieldset's inputs are not in the form data.
    pub fn submit(&self) {
        if !self.answers.is_alive() {
            return;
        }
        let enabled = self.enabled();
        if let Some(&i) = enabled.iter().find(|&&i| !self.valid(i)) {
            self.set_answer(i, ItemAnswer::attempt);
            self.open(i);
            return;
        }
        let answers = self.answers.get_untracked();
        let submitted = enabled
            .iter()
            .filter_map(|&i| {
                let (item, a) = (self.items.get(i)?, answers.get(i)?);
                Some(QuestionnaireAnswer {
                    name: item.name.clone(),
                    values: a.values(item, &self.words(i)),
                })
            })
            .collect();
        if let Some(f) = &self.props.on_submit {
            f.call((self.clone(), submitted));
        }
    }

    /// Back to the default answers and the opening question (a form reset),
    /// then `on_reset`.
    pub fn reset(&self) {
        if !self.answers.is_alive() {
            return;
        }
        self.answers.set(self.items.iter().map(ItemAnswer::initial).collect());
        for (field, item) in self.fields.iter().zip(self.items.iter()) {
            field.set_text(item.default_value.clone());
        }
        self.open(self.start);
        if let Some(f) = &self.props.on_reset {
            f.call(self.clone());
        }
    }

    /// The questionnaire's keys, seen once the focus is inside it: arrows
    /// move between questions and choices, ⌘/Ctrl+Enter confirms, and a
    /// shortcut key picks its choice. Keys a text box takes never get here.
    fn key(&self, ev: &KeyEvent) -> bool {
        let m = ev.modifiers;
        if ev.is(NamedKey::Enter) && (m.command || m.control) && !m.alt && !m.shift {
            self.confirm();
            return true;
        }
        if m.command || m.control || m.alt {
            return false;
        }
        let i = self.active();
        if ev.is(NamedKey::ArrowLeft) {
            self.previous();
            return true;
        }
        if ev.is(NamedKey::ArrowRight) {
            if self.active_status() != Some(QuestionnaireStatus::Unanswered) {
                self.next();
            }
            return true;
        }
        if ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowUp) {
            return self.move_choice_focus(i, ev.is(NamedKey::ArrowDown));
        }
        let typed = ev.text.as_deref().and_then(|t| t.chars().next());
        let picked = self.shortcuts().zip(typed).and_then(|(s, c)| s.index(c));
        let Some((k, item)) = picked.zip(self.active_item()) else {
            return false;
        };
        let Some(value) = item.choices.get(k) else {
            return false;
        };
        if let Some(h) = self.choice_focus.get(i).and_then(|f| f.get(k)) {
            gui::focus::set_focus(Some(h.id()), true);
        }
        self.choose(&item.name, value);
        true
    }

    fn move_choice_focus(&self, i: usize, down: bool) -> bool {
        let Some(handles) = self.choice_focus.get(i) else {
            return false;
        };
        let Some(at) = handles.iter().position(|h| h.is_focused()) else {
            return false;
        };
        let to = if down { at.checked_add(1) } else { at.checked_sub(1) };
        match to.and_then(|t| handles.get(t)) {
            Some(h) => {
                gui::focus::set_focus(Some(h.id()), true);
                true
            }
            None => false,
        }
    }
}

/// The questionnaire around a part (Vue's `injectQuestionnaireContext`).
/// Called from the setup of the part `part`, made at `at` in the caller's
/// code: outside a `questionnaire` it is a reported error and `None`.
fn use_questionnaire(part: &'static str, at: &'static Location<'static>) -> Option<Questionnaire> {
    use_root_at::<Questionnaire>(part, "questionnaire", at)
}

/// The question the part `part`, made at `at`, sits in: outside a
/// `questionnaire_item` it is a reported error and `None`.
fn use_item(part: &'static str, at: &'static Location<'static>) -> Option<ItemContext> {
    use_root_at::<ItemContext>(part, "questionnaire_item", at)
}

/// The question a part sits in (Vue's item context): its name.
#[derive(Clone)]
struct ItemContext(String);

/// The item a questionnaire opens on: `default_item` when it takes part,
/// else the first that does (Vue's `getInitialItemName`).
fn opening(items: &[QuestionnaireItem], disabled: &[bool], default_item: Option<&str>) -> usize {
    let enabled = |i: &usize| !disabled.get(*i).copied().unwrap_or(true);
    default_item
        .and_then(|name| items.iter().position(|i| i.name == name))
        .filter(enabled)
        .or_else(|| (0..items.len()).find(enabled))
        .unwrap_or(0)
}
/// The progress box's least width: `min-w-[14ch]`, fourteen of Inter's `0`
/// at `text-xs` (108.406px in Chrome, QuestionnaireCardDemo).
const PROGRESS_MIN_WIDTH: f32 = 108.406;

/// The form: a column holding progress, the items and the actions; it
/// keeps the answers and the open question, and takes the questionnaire's
/// keys. `items` are its questions in order (Vue's `items`).
#[must_use]
pub fn questionnaire(items: Vec<QuestionnaireItem>) -> QuestionnaireRoot {
    let design = crate::use_design();
    let props = QuestionnaireProps::new(items);
    let root = div()
        .named("questionnaire")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(move || design.questionnaire().root_gap);
    QuestionnaireRoot { props, root }
}

/// Owns the answers and the currently active question for its child parts.
#[derive(Clone)]
pub struct QuestionnaireRoot {
    props: QuestionnaireProps,
    root: Div,
}

impl Styled for QuestionnaireRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for QuestionnaireRoot {
    fn into_element(self) -> Element {
        let Self { props, root } = self;
        gui::component::once::component(move || {
            let q = Questionnaire::new(props);
            provide(q.clone());
            root.on_key_down(move |ev| q.key(ev))
        })
        .into_element()
    }
}

/// Parts available within the questionnaire.
#[derive(Clone, Copy)]
pub struct QuestionnaireParts<'s>(crate::part::Brand<'s>);

/// Parts available within one question.
///
/// ```compile_fail
/// shadcn::questionnaire(vec![]).compose(|root, form| root.child(form.input()));
/// ```
#[derive(Clone, Copy)]
pub struct QuestionParts<'s>(crate::part::Brand<'s>);

/// A questionnaire part can be styled and composed only in its originating scope.
///
/// An unrelated container cannot install a question's input.
/// ```compile_fail,E0277
/// shadcn::questionnaire(vec![]).compose(|root, form| {
///     root.child(form.item("task").compose(|item, parts| {
///         let _ = gui::div().child(parts.input());
///         item
///     }))
/// });
/// ```
///
/// A different form cannot provide the action row, even inside a nested build.
/// ```compile_fail
/// shadcn::questionnaire(vec![]).compose(|outer, form| {
///     let _ = shadcn::questionnaire(vec![]).compose(|inner, _| {
///         inner.child(form.actions(|row| row.next("Next")))
///     });
///     outer
/// });
/// ```
#[must_use]
pub struct QuestionnaireNode<'s, T = Div> {
    node: T,
    brand: crate::part::Brand<'s>,
}

impl<'s, T> QuestionnaireNode<'s, T> {
    fn new(node: T) -> Self {
        Self {
            node,
            brand: Default::default(),
        }
    }

    /// A scoped child with its concrete widget type erased, for a list of mixed children.
    pub fn erased(self) -> QuestionnaireNode<'s, Element>
    where
        T: IntoElement,
    {
        QuestionnaireNode::new(self.node.into_element())
    }
}

impl<T> Fluent for QuestionnaireNode<'_, T> {}

impl<T: Styled> Styled for QuestionnaireNode<'_, T> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.node.style_and_bindings()
    }

    fn node_interaction(&self) -> Option<gui::Interaction> {
        self.node.node_interaction()
    }
}

impl<'s> QuestionnaireNode<'s> {
    /// Append a typed child from the same questionnaire scope.
    pub fn child<T: IntoElement>(self, child: QuestionnaireNode<'s, T>) -> Self {
        Self::new(self.node.child(child.node))
    }

    /// Append typed children in their display order.
    pub fn children<T: IntoElement>(self, children: impl IntoIterator<Item = QuestionnaireNode<'s, T>>) -> Self {
        Self::new(self.node.children(children.into_iter().map(|c| c.node)))
    }
}

impl<'s> QuestionnaireNode<'s, QuestionnaireRoot> {
    /// Append a typed child from the same questionnaire scope.
    pub fn child<T: IntoElement>(self, child: QuestionnaireNode<'s, T>) -> Self {
        Self::new(self.node.child(child.node))
    }
}

impl QuestionnaireRoot {
    /// Build the form's children in its scope.
    pub fn compose(
        self,
        body: impl for<'s> FnOnce(QuestionnaireNode<'s, Self>, QuestionnaireParts<'s>) -> QuestionnaireNode<'s, Self>,
    ) -> Self {
        body(QuestionnaireNode::new(self), QuestionnaireParts(Default::default())).node
    }
    /// Append content within the root's questionnaire context.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }

    fn with_props(mut self, edit: impl FnOnce(&mut QuestionnaireProps)) -> Self {
        edit(&mut self.props);
        self
    }
    /// The question it opens on, when it takes part (Vue's `default-item`).
    #[must_use]
    pub fn default_item(self, name: &str) -> Self {
        let name = name.to_owned();
        self.with_props(|p| p.item = p.item.clone().with_default(name))
    }

    /// The open question's name, kept by the caller both ways
    /// (`v-model:item`).
    #[must_use]
    pub fn item(self, model: Model<String>) -> Self {
        self.with_props(|p| p.item = p.item.clone().with_model(model))
    }

    /// The open question's name as the caller shows it (`:item`): a move to
    /// another question only calls [`Self::on_item_change`].
    #[must_use]
    pub fn item_value<M>(self, name: impl gui::value::IntoValue<String, M>) -> Self {
        self.with_props(|p| p.item = p.item.clone().with_value(name))
    }

    /// Called with the name of each question opened (`@update:item`).
    #[must_use]
    pub fn on_item_change(self, f: impl Into<gui::Callback<String>>) -> Self {
        self.with_props(|p| p.item = p.item.clone().on_change(f))
    }

    /// The keys that pick a choice (`:shortcuts`), read as they change.
    #[must_use]
    pub fn shortcuts<M>(self, shortcuts: impl gui::value::IntoValue<Option<QuestionnaireShortcuts>, M>) -> Self {
        let shortcuts = shortcuts.into_value();
        self.with_props(|p| {
            p.shortcuts = Some(gui::Derive::new(move |()| match &shortcuts {
                gui::value::Value::Fixed(v) => *v,
                gui::value::Value::Bound(f) => f(),
            }))
        })
    }

    /// Called with the questionnaire and every answer once all are valid (`@submit`).
    #[must_use]
    pub fn on_submit(self, f: impl Into<Callback<(Questionnaire, Vec<QuestionnaireAnswer>)>>) -> Self {
        let f = f.into();
        self.with_props(|p| p.on_submit = Some(f))
    }

    /// Called with the questionnaire, the item's name and the choice's value
    /// each time a choice is checked or unchecked (a choice's `@change`).
    #[must_use]
    pub fn on_change(self, f: impl Into<Callback<(Questionnaire, String, String)>>) -> Self {
        let f = f.into();
        self.with_props(|p| p.on_change = Some(f))
    }

    /// Called after the answers are reset (`@reset`).
    #[must_use]
    pub fn on_reset(self, f: impl Into<Callback<Questionnaire>>) -> Self {
        let f = f.into();
        self.with_props(|p| p.on_reset = Some(f))
    }
}

/// Where the questionnaire stands, for a progress of one's own (the
/// progress slot's props).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuestionnaireProgressState {
    /// The open question's place, from 1.
    pub current: usize,
    /// Number of questions represented by this progress update.
    pub total: usize,
}

/// What a part of one question is given: the question's name.
#[derive(Clone)]
pub struct QuestionnaireItemView {
    name: String,
    root: Div,
    at: &'static Location<'static>,
}

impl<'s> QuestionnaireNode<'s, QuestionnaireItemView> {
    /// The question owns its prompts, choices and validation feedback.
    pub fn compose(
        self,
        body: impl for<'i> FnOnce(QuestionnaireNode<'i>, QuestionParts<'i>) -> QuestionnaireNode<'i>,
    ) -> Self {
        let QuestionnaireItemView { root, name, at } = self.node;
        let root = body(QuestionnaireNode::new(root), QuestionParts(Default::default())).node;
        Self::new(QuestionnaireItemView { root, name, at })
    }

    /// Install this question directly on a section of the form's card.
    pub fn card_section<'c>(
        self,
        section: QuestionnaireCardSection<'s, 'c>,
        parts: impl for<'p, 'i> FnOnce(
            QuestionnaireCardPart<'i, 'p, crate::CardScope>,
            QuestionParts<'i>,
        ) -> QuestionnaireCardPart<'i, 'p, crate::CardScope>,
    ) -> crate::FilledCardSection<'c> {
        let QuestionnaireItemView { root, name, at } = self.node;
        section.section.wrap(
            root,
            |p| parts(QuestionnaireNode::new(p), QuestionParts(Default::default())).node,
            |root| QuestionnaireItemView { root, name, at },
        )
    }
}

/// A card slot inside a questionnaire. Both its card lifetime and its questionnaire scope are retained.
pub type QuestionnaireCardPart<'s, 'p, K> = QuestionnaireNode<'s, crate::base_parts::Parts<'p, K>>;

/// A section belonging to this card and this form.
pub struct QuestionnaireCardSection<'s, 'c> {
    section: crate::CardSection<'c>,
    brand: crate::part::Brand<'s>,
}

impl<'c> QuestionnaireCardSection<'_, 'c> {
    /// An ordinary section without questionnaire behaviour.
    pub fn fill(
        self,
        node: Div,
        parts: impl for<'p> FnOnce(
            crate::base_parts::Parts<'p, crate::CardScope>,
        ) -> crate::base_parts::Parts<'p, crate::CardScope>,
    ) -> crate::FilledCardSection<'c> {
        self.section.fill(node, parts)
    }
}

impl<'s, K> QuestionnaireCardPart<'s, '_, K> {
    /// Append a typed child from the same questionnaire scope.
    pub fn child<T: IntoElement>(self, child: QuestionnaireNode<'s, T>) -> Self {
        Self::new(self.node.child(child.node))
    }

    /// Append arbitrary visible content inside the scoped part.
    pub fn content_child(self, child: impl IntoElement) -> Self {
        Self::new(self.node.child(child))
    }
}

impl<'s> QuestionnaireCardPart<'s, '_, crate::CardScope> {
    /// Build a section using the current questionnaire's part constructors.
    pub fn section(
        self,
        f: impl for<'c> FnOnce(QuestionnaireCardSection<'s, 'c>) -> crate::FilledCardSection<'c>,
    ) -> Self {
        Self::new(self.node.section(|section| {
            f(QuestionnaireCardSection {
                section,
                brand: Default::default(),
            })
        }))
    }
    /// Build the header for this question section.
    pub fn header(
        self,
        f: impl for<'p> FnOnce(
            QuestionnaireCardPart<'s, 'p, crate::CardHeaderScope>,
        ) -> QuestionnaireCardPart<'s, 'p, crate::CardHeaderScope>,
    ) -> Self {
        Self::new(self.node.header(|p| f(QuestionnaireNode::new(p)).node))
    }
    /// Build the main content for this question section.
    pub fn content(
        self,
        f: impl for<'p> FnOnce(
            QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
        ) -> QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
    ) -> Self {
        Self::new(self.node.content(|p| f(QuestionnaireNode::new(p)).node))
    }
    /// Build the footer for this question section.
    pub fn footer(
        self,
        f: impl for<'p> FnOnce(
            QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
        ) -> QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
    ) -> Self {
        Self::new(self.node.footer(|p| f(QuestionnaireNode::new(p)).node))
    }
}

impl<'s> QuestionnaireCardPart<'s, '_, crate::CardHeaderScope> {
    /// Set the explanatory text shown in this header.
    pub fn description(self, description: impl Into<String>) -> Self {
        Self::new(self.node.description(description))
    }
    /// Build the action placed beside the question header.
    pub fn action(
        self,
        f: impl for<'p> FnOnce(
            QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
        ) -> QuestionnaireCardPart<'s, 'p, crate::base_parts::Content>,
    ) -> Self {
        Self::new(self.node.action(|p| f(QuestionnaireNode::new(p)).node))
    }
}

impl IntoElement for QuestionnaireItemView {
    fn into_element(self) -> Element {
        let Self { root, name, at } = self;
        gui::component::once::component(move || {
            let Some(q) = use_questionnaire("questionnaire_item", at) else {
                return Element::Empty;
            };
            let index = q.index(&name);
            provide(ItemContext(name));
            root.into_element().restyle(move |style| {
                if index.is_some_and(|i| i == q.active() && !q.is_disabled(i)) {
                    style
                } else {
                    style.display(Display::None)
                }
            })
        })
        .into_element()
    }
}

/// What a choice is given. Its label is the parent's slot, made anew by
/// each render: never equal.
#[derive(Clone)]
pub struct QuestionnaireChoiceProps {
    value: String,
    label: Element,
    description: Option<String>,
    /// Where the caller's code made it (a report of a missing root names it).
    at: &'static Location<'static>,
}

impl PartialEq for QuestionnaireChoiceProps {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

fn choice(q: &Questionnaire, name: &str, p: &QuestionnaireChoiceProps) -> Div {
    let t = crate::theme::use_theme();
    let design = crate::use_design();
    let (value, description) = (p.value.as_str(), p.description.as_deref());
    let i = q.index(name).unwrap_or_default();
    let item = q.items.get(i).cloned();
    let k = item
        .as_ref()
        .and_then(|it| it.choices.iter().position(|v| v == value))
        .unwrap_or_default();
    let multiple = item.as_ref().is_some_and(|it| it.multiple);
    let (answers, name_of_choice) = (q.clone(), value.to_owned());
    let checked = gui::Computed::new(move || {
        answers
            .items
            .get(i)
            .is_some_and(|it| answers.answer(i).checked(it, &answers.words(i), &name_of_choice))
    });
    let state = q.clone();
    let invalid = gui::Computed::new(move || state.invalid(i));
    let state = q.clone();
    let shortcut = move || state.shortcuts().and_then(|s| s.key(k));
    let focus = q.choice_focus.get(i).and_then(|f| f.get(k)).copied();

    // Vue's `translate-y-[--spacing(0.45)]` (`translate-y-0.5` beside a
    // description): moved down without taking room, as a relative offset is.
    let nudge = if description.is_some() { 2.0 } else { 1.8 };
    let indicator = div()
        .named("questionnaire-choice-indicator")
        .display(Display::Flex)
        .size(16.0)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .top(nudge)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .border(1.0)
        .radius(move || {
            if multiple {
                t.corner(design.check().corner)
            } else {
                9999.0
            }
        })
        .border_color(move || {
            t.color(if checked.get() {
                ColorRole::Primary
            } else {
                ColorRole::Input
            })
        })
        .background(move || {
            let t = t.colors();
            if checked.get() {
                Some(t.primary)
            } else {
                t.dark.then(|| t.input.opacity(0.3))
            }
        })
        .text_color(move || checked.get().then(|| t.color(ColorRole::PrimaryForeground)))
        .child(gui::component::show(
            move || checked.get(),
            move || {
                if multiple {
                    icon(Icon::Check).size(14.0).into_element()
                } else {
                    div()
                        .size(8.0)
                        .radius(9999.0)
                        .background(move || t.color(ColorRole::PrimaryForeground))
                        .into_element()
                }
            },
        ));
    let key = gui::component::dynamic_view(shortcut, move |c| {
        c.map(|c| {
            div()
                .named("questionnaire-choice-shortcut")
                .display(Display::Flex)
                .size(move || design.questionnaire().shortcut_size)
                .flex_shrink(0.0)
                .position(Position::Relative)
                .top(nudge)
                .margin_left(Length::Auto)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || t.corner(design.questionnaire().shortcut_corner))
                .border(1.0)
                .border_color(move || t.color(ColorRole::Input))
                .background(move || t.ink(design.questionnaire().shortcut_fill))
                .shadow(move || t.shadow(design.questionnaire().shadow))
                .font_family(FontFamily::GEIST_MONO)
                .font_weight(500)
                .text_size(10.0)
                .line_height(10.0)
                .text_color(move || t.color(ColorRole::MutedForeground))
                .child(c.to_string())
        })
    });

    let (q2, name2, value2) = (q.clone(), name.to_owned(), value.to_owned());
    let (q3, value3) = (q.clone(), value.to_owned());
    let it = Interaction::new();
    div()
        .named("questionnaire-choice")
        .interaction(it)
        .transition(Properties::COLORS)
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(move || design.questionnaire().choice_gap)
        .min_height(44.0)
        .padding_x(move || design.questionnaire().padding[0])
        .padding_y(move || design.questionnaire().padding[1])
        .radius(move || t.corner(design.questionnaire().corner))
        .border(1.0)
        .shadow(move || t.shadow(design.questionnaire().shadow))
        .text_size(move || t.text(design.text().body).size)
        .line_height(move || t.text(design.text().body).line_height)
        .text_align(TextAlign::Left)
        .cursor(Cursor::Pointer)
        .bound_focus_ring(it, move || match (invalid.get(), checked.get()) {
            (true, _) => t.color(ColorRole::Destructive),
            (false, true) => t.ink(design.questionnaire().checked_border),
            (false, false) => t.color(ColorRole::Input),
        })
        .background(move || {
            let part = design.questionnaire();
            t.ink(if checked.get() {
                part.checked
            } else if it.hovered() {
                part.hover
            } else {
                part.rest
            })
        })
        .when_some(focus, Div::track_focus)
        .on_click(move |_| q2.choose(&name2, &value2))
        // Enter on a checked choice moves on, as Vue's answer Enter does.
        .on_key_down(move |ev| {
            if !ev.is(NamedKey::Enter) || ev.modifiers.command || ev.modifiers.control {
                return false;
            }
            let words = q3.words(i);
            let checked = q3
                .items
                .get(i)
                .is_some_and(|it| q3.answer(i).checked(it, &words, &value3));
            if checked {
                q3.confirm();
            }
            true
        })
        .child(indicator)
        .child(
            div()
                .named("questionnaire-choice-label")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex(Flex::grow(1.0))
                .min_width(0.0)
                .gap(move || design.questionnaire().content_gap)
                .line_height(LineHeight::Relative(1.375))
                .child(p.label.clone())
                .child(description.map(choice_description)),
        )
        .child(key)
}

/// A choice's second line, muted.
fn choice_description(description: &str) -> Text {
    text(description)
        .named("questionnaire-choice-description")
        .text_color(|| theme().muted_foreground)
}

/// What [`QuestionParts::input`] is given.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionnaireInputProps {
    placeholder: Option<String>,
    /// Where the caller's code made it (a report of a missing root names it).
    at: &'static Location<'static>,
}

/// A [`QuestionParts::input`] being built.
pub struct QuestionnaireInput(QuestionnaireInputProps);

impl QuestionnaireInput {
    /// Set the hint shown while the question's input is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.0.placeholder = Some(placeholder.into());
        self
    }
}

impl IntoElement for QuestionnaireInput {
    fn into_element(self) -> Element {
        let props = self.0;
        gui::component::once::component(move || {
            let q = use_questionnaire("questionnaire_input", props.at);
            let item = use_item("questionnaire_input", props.at);
            let (Some(q), Some(ItemContext(name))) = (q, item) else {
                return Element::Empty;
            };
            let Some(i) = q.index(&name) else {
                return Element::Empty;
            };
            let Some(field) = q.fields.get(i).copied() else {
                return Element::Empty;
            };
            let t = crate::theme::use_theme();
            input()
                .field(field)
                .named("questionnaire-input")
                .transition(Properties::COLOR | Properties::SHADOW | Properties::BACKGROUND)
                .when_some(props.placeholder, crate::input::Input::placeholder)
                .map(move |el| el.selection_color(move || t.color(crate::theme::ColorRole::Primary)))
                .into_element()
                .restyle(move |mut style| {
                    if q.invalid(i) {
                        let colors = t.colors();
                        style.border_color = Some(colors.destructive);
                        style.ring = destructive_ring(gui::Style::default(), &colors).ring;
                    }
                    style
                })
        })
        .into_element()
    }
}

/// The error part, made by the public constructor `part`.
fn error_part(
    part: &'static str,
    message: Option<gui::value::Value<String>>,
    at: &'static Location<'static>,
) -> ComponentElement {
    gui::component::once::component(move || {
        let (q, item) = (use_questionnaire(part, at), use_item(part, at));
        let (Some(q), Some(ItemContext(name))) = (q, item) else {
            return Element::Empty;
        };
        let Some(i) = q.index(&name) else {
            return Element::Empty;
        };
        let message = message.unwrap_or_else(|| {
            gui::value::Value::Fixed({
                if q.items.get(i).is_some_and(|it| it.required) {
                    "Choose an answer to continue.".to_owned()
                } else {
                    "Choose an answer or skip this question.".to_owned()
                }
            })
        });
        let t = crate::theme::use_theme();
        let message = match message {
            gui::value::Value::Fixed(s) => text(s),
            gui::value::Value::Bound(f) => gui::text_bound(move || f()),
        };
        message
            .named("questionnaire-error")
            .display(move || if q.invalid(i) { Display::Block } else { Display::None })
            .text_size(14.0)
            .line_height(20.0)
            .text_color(move || t.color(crate::theme::ColorRole::Destructive))
            .into_element()
    })
}

/// Which navigation button a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nav {
    Previous,
    Skip,
    Next,
    Submit,
}

impl Nav {
    /// The public part that makes it.
    fn part(self) -> &'static str {
        match self {
            Self::Previous => "questionnaire_previous",
            Self::Skip => "questionnaire_skip",
            Self::Next => "questionnaire_next",
            Self::Submit => "questionnaire_submit",
        }
    }
}

/// When a navigation button is disabled: from the open question's status
/// (the buttons' slot `status`).
type DisabledWhen = gui::Derive<Option<QuestionnaireStatus>, bool>;

/// What a navigation button is given.
#[derive(Clone)]
pub struct QuestionnaireNavProps {
    nav: Nav,
    label: String,
    variant: ButtonVariant,
    disabled_when: Option<DisabledWhen>,
    /// Where the caller's code made it (a report of a missing root names it).
    at: &'static Location<'static>,
}

impl PartialEq for QuestionnaireNavProps {
    fn eq(&self, other: &Self) -> bool {
        // `disabled_when` compares by pointer: one made anew is not equal.
        self.disabled_when == other.disabled_when
            && (self.nav, &self.label, self.variant) == (other.nav, &other.label, other.variant)
    }
}

/// A navigation button being built.
pub struct QuestionnaireNav(QuestionnaireNavProps);

impl QuestionnaireNav {
    #[track_caller]
    fn new(nav: Nav, label: &str) -> Self {
        Self(QuestionnaireNavProps {
            nav,
            label: label.to_owned(),
            variant: ButtonVariant::Default,
            disabled_when: None,
            at: Location::caller(),
        })
    }

    /// Drawn as `variant` (Vue's `variant` on the button).
    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.0.variant = variant;
        self
    }

    /// Disabled while `f` says so of the open question's status (Vue's
    /// `v-slot="{ status }" :disabled="…"`).
    #[must_use]
    pub fn disabled_when(mut self, f: impl Into<DisabledWhen>) -> Self {
        self.0.disabled_when = Some(f.into());
        self
    }
}

impl QuestionnaireNav {
    fn element(self) -> Element {
        let p = self.0;
        gui::component::once::component(move || {
            let Some(q) = use_questionnaire(p.nav.part(), p.at) else {
                return Element::Empty;
            };
            let shown = q.clone();
            let nav = p.nav;
            nav_button(q, &p)
                .display(move || {
                    if match nav {
                        Nav::Previous => shown.total() > 1 && !shown.first(),
                        Nav::Skip => shown.active_item().is_some_and(|it| !it.required),
                        Nav::Next => shown.total() > 1 && !shown.last(),
                        Nav::Submit => shown.total() > 0 && shown.last(),
                    } {
                        Display::Flex
                    } else {
                        Display::None
                    }
                })
                .into_element()
        })
        .into_element()
    }
}

fn nav_button(q: Questionnaire, p: &QuestionnaireNavProps) -> Div {
    let disabled_when = p.disabled_when.clone();
    let status = q.clone();
    let disabled = move || disabled_when.as_ref().is_some_and(|f| f.call(status.active_status()));
    let (name, column) = match p.nav {
        Nav::Previous => ("questionnaire-previous", 1),
        Nav::Skip => ("questionnaire-skip", 2),
        Nav::Next => ("questionnaire-next", 3),
        Nav::Submit => ("questionnaire-submit", 3),
    };
    let variant = match p.nav {
        Nav::Previous | Nav::Skip => ButtonVariant::Outline,
        Nav::Next | Nav::Submit => p.variant,
    };
    let nav = p.nav;
    let b = button(variant, ButtonSize::Default)
        .named(name)
        .grid_column_start(column)
        .grid_row_start(1)
        .child(p.label.clone())
        .disabled(disabled)
        .on_click(move |_| match nav {
            Nav::Previous => q.previous(),
            Nav::Skip => q.skip(),
            Nav::Next => q.next(),
            Nav::Submit => q.submit(),
        });
    if nav == Nav::Previous {
        let mut b = b;
        b.style_mut().justify_self = Some(Align::Start);
        b.into_div()
    } else {
        b.justify_self(Align::End).into_div()
    }
}

impl<'s> QuestionnaireParts<'s> {
    /// A card whose sections and footer can host this form's parts.
    pub fn card(
        &self,
        parts: impl for<'p> FnOnce(
            QuestionnaireCardPart<'s, 'p, crate::CardScope>,
        ) -> QuestionnaireCardPart<'s, 'p, crate::CardScope>,
    ) -> QuestionnaireNode<'s> {
        QuestionnaireNode::new(crate::card(|p| parts(QuestionnaireNode::new(p)).node))
    }
    /// Ordinary content to place alongside a scoped child.
    pub fn content(&self, content: impl IntoElement) -> QuestionnaireNode<'s, Element> {
        QuestionnaireNode::new(content.into_element())
    }
    /// A row whose children keep the form's scope.
    pub fn row(&self, children: impl IntoIterator<Item = QuestionnaireNode<'s, Element>>) -> QuestionnaireNode<'s> {
        QuestionnaireNode::new(gui::row(|lay| {
            for child in children {
                lay.hug(child.node);
            }
        }))
    }

    /// "Question 2 of 3".
    #[track_caller]
    pub fn progress(&self) -> QuestionnaireNode<'s> {
        self.progress_with(|s| text(format!("Question {} of {}", s.current, s.total)).into_element())
    }

    /// The progress box around what `content` makes of the questionnaire's
    /// place (Vue's progress slot, with its `current` and `total`).
    #[track_caller]
    pub fn progress_with(
        &self,
        content: impl Fn(QuestionnaireProgressState) -> Element + 'static,
    ) -> QuestionnaireNode<'s> {
        let root = div()
            .named("questionnaire-progress")
            .align_self(Align::Start)
            .min_width(PROGRESS_MIN_WIDTH)
            .text_size(12.0)
            .line_height(16.0)
            .font_weight(500)
            .text_color(|| theme().muted_foreground)
            .tabular_nums(true);
        let at = Location::caller();
        let content = Rc::new(content);
        QuestionnaireNode::new(root.child(gui::component::once::component(move || {
            let q = use_questionnaire("questionnaire_progress", at);
            gui::component::dynamic_view(
                move || q.as_ref().map_or((0, 0), |q| (q.current(), q.total())),
                move |&(current, total)| content(QuestionnaireProgressState { current, total }),
            )
        })))
    }

    /// One question, shown while it is the open one (Vue hides the rest). Fill
    /// it with title, description, choices and error: they belong to it.
    #[track_caller]
    pub fn item(&self, name: &str) -> QuestionnaireNode<'s, QuestionnaireItemView> {
        let design = crate::use_design();
        let root = div()
            .named("questionnaire-item")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(move || design.questionnaire().item_gap)
            .min_width(0.0);
        QuestionnaireNode::new(QuestionnaireItemView {
            name: name.to_owned(),
            root,
            at: Location::caller(),
        })
    }

    /// The row of previous, skip and next (or submit), each in its own column.
    pub fn actions(
        &self,
        parts: impl for<'a> FnOnce(
            crate::base_parts::Parts<'a, QuestionnaireActions>,
        ) -> crate::base_parts::Parts<'a, QuestionnaireActions>,
    ) -> QuestionnaireNode<'s> {
        let design = crate::use_design();
        let grid = div()
            .named("questionnaire-actions")
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Auto, gui::Track::Auto])
            .align_items(Align::Center)
            .width(pct(100.0))
            // The base's `min-h-11` is a utility: it wins over the style's `sm:min-h-9`, which sits in the
            // components layer (Chrome measures the row 44 tall in every style).
            .min_height(44.0)
            .gap(move || design.questionnaire().action_gap);
        QuestionnaireNode::new(crate::base_parts::build(grid, QuestionnaireActions, parts))
    }
}

/// Navigation controls can only be installed in the action row that supplies this scope.
///
/// ```compile_fail
/// let _ = shadcn::questionnaire(vec![]).compose(|root, form| {
///     let _ = gui::div().child(form.actions(|row| row.next("Next")));
///     root
/// });
/// ```
#[non_exhaustive]
pub struct QuestionnaireActions;

impl crate::base_parts::Parts<'_, QuestionnaireActions> {
    /// A next button with custom validation or styling.
    #[track_caller]
    pub fn next_with(self, label: &str, configure: impl FnOnce(QuestionnaireNav) -> QuestionnaireNav) -> Self {
        self.child(configure(QuestionnaireNav::new(Nav::Next, label)).element())
    }

    /// A submit button with custom validation or styling.
    #[track_caller]
    pub fn submit_with(self, label: &str, configure: impl FnOnce(QuestionnaireNav) -> QuestionnaireNav) -> Self {
        self.child(configure(QuestionnaireNav::new(Nav::Submit, label)).element())
    }

    /// Back one question; hidden on the first.
    #[track_caller]
    pub fn previous(self, label: &str) -> Self {
        self.child(QuestionnaireNav::new(Nav::Previous, label).element())
    }

    /// On to the next question; hidden on the last.
    #[track_caller]
    pub fn next(self, label: &str) -> Self {
        self.child(QuestionnaireNav::new(Nav::Next, label).element())
    }

    /// Skip this question; shown only on optional questions.
    #[track_caller]
    pub fn skip(self, label: &str) -> Self {
        self.child(QuestionnaireNav::new(Nav::Skip, label).element())
    }

    /// Submit every answer; shown only on the last question.
    #[track_caller]
    pub fn submit(self, label: &str) -> Self {
        self.child(QuestionnaireNav::new(Nav::Submit, label).element())
    }

    /// `button` as the form's reset (`type="reset"`): back to the default
    /// answers and the opening question, then the questionnaire's `on_reset`.
    #[track_caller]
    pub fn reset(self, button: impl Into<Div>) -> Self {
        let button = button.into();
        let at = Location::caller();
        self.child(gui::component::once::component(move || {
            let q = use_questionnaire("questionnaire_reset", at);
            button.on_click(move |_| {
                if let Some(q) = &q {
                    q.reset();
                }
            })
        }))
    }
}

impl<'s> QuestionParts<'s> {
    /// The form's progress shown inside this question.
    pub fn progress(&self) -> QuestionnaireNode<'s> {
        QuestionnaireParts(self.0).progress()
    }

    /// Build the progress display from the questionnaire's current progress state.
    pub fn progress_with(
        &self,
        content: impl Fn(QuestionnaireProgressState) -> Element + 'static,
    ) -> QuestionnaireNode<'s> {
        QuestionnaireParts(self.0).progress_with(content)
    }

    /// The question.
    pub fn title(&self, title: impl Into<String>) -> QuestionnaireNode<'s, Text> {
        let design = crate::use_design();
        let t = crate::use_theme();
        QuestionnaireNode::new(
            text(title)
                .named("questionnaire-title")
                .text_size(move || t.text(design.questionnaire().title).size)
                .line_height(move || t.text(design.questionnaire().title).line_height)
                .font_weight(move || design.questionnaire().title.weight)
                .text_wrap(WrapStyle::Pretty),
        )
    }

    /// Help under the question. The title is the item's legend, outside the
    /// item's gap, so the description sits straight under it.
    pub fn description(&self, description: impl Into<String>) -> QuestionnaireNode<'s, Text> {
        let design = crate::use_design();
        let t = crate::use_theme();
        QuestionnaireNode::new(
            text(description)
                .named("questionnaire-description")
                .margin_top(move || -design.questionnaire().item_gap)
                .text_size(move || t.text(design.text().description).size)
                .line_height(move || t.text(design.text().description).line_height)
                .text_wrap(WrapStyle::Pretty)
                .text_color(|| theme().muted_foreground),
        )
    }

    /// The column of [`Self::choice`]s and the [`QuestionParts::input`].
    pub fn choices(&self) -> QuestionnaireNode<'s> {
        let design = crate::use_design();
        QuestionnaireNode::new(
            div()
                .named("questionnaire-choices")
                .display(Display::Grid)
                .gap(move || design.questionnaire().choices_gap)
                .min_width(0.0),
        )
    }

    /// A choice of the question it sits in, with `value`: a box (radio or
    /// checkbox), its `label` with an optional muted second line, and its
    /// shortcut key.
    #[track_caller]
    pub fn choice(
        &self,
        value: &str,
        label: impl IntoElement,
        description: Option<&str>,
    ) -> QuestionnaireNode<'s, ComponentElement> {
        let props = QuestionnaireChoiceProps {
            value: value.to_owned(),
            label: label.into_element(),
            description: description.map(str::to_owned),
            at: Location::caller(),
        };
        QuestionnaireNode::new(gui::component::once::component(move || {
            let q = use_questionnaire("questionnaire_choice", props.at);
            let item = use_item("questionnaire_choice", props.at);
            let (Some(q), Some(ItemContext(name))) = (q, item) else {
                return Element::Empty;
            };
            choice(&q, &name, &props).into_element()
        }))
    }

    /// The text box for an answer of one's own, after the choices of an item
    /// declared [`QuestionnaireItem::with_input`].
    #[track_caller]
    pub fn input(&self) -> QuestionnaireNode<'s, QuestionnaireInput> {
        QuestionnaireNode::new(QuestionnaireInput(QuestionnaireInputProps {
            placeholder: None,
            at: Location::caller(),
        }))
    }

    /// What is missing, shown once moving on was tried without an answer.
    #[track_caller]
    pub fn error(&self) -> QuestionnaireNode<'s, ComponentElement> {
        QuestionnaireNode::new(error_part("questionnaire_error", None, Location::caller()))
    }

    /// The error with a message of one's own (Vue's error slot), shown while
    /// the question is invalid; an empty message keeps an empty line.
    #[track_caller]
    pub fn error_with<M>(
        &self,
        message: impl gui::value::IntoValue<String, M>,
    ) -> QuestionnaireNode<'s, ComponentElement> {
        QuestionnaireNode::new(error_part(
            "questionnaire_error_with",
            Some(message.into_value()),
            Location::caller(),
        ))
    }
}
impl QuestionnaireNode<'_, QuestionnaireInput> {
    /// Set the hint shown when the answer input has no value.
    pub fn placeholder(self, words: impl Into<String>) -> Self {
        Self::new(self.node.placeholder(words))
    }
}

#[cfg(test)]
mod getter_tests {
    use super::*;
    #[test]
    fn getter_wrapper_tracks_current_question_and_only_requests_changes() {
        let owner = gui::Scope::new();
        owner.run(|| {
            let selected = gui::Signal::new(String::new());
            let requested = gui::Signal::new(String::new());
            let root = questionnaire(Vec::new())
                .item_value(move || selected.get())
                .on_item_change(move |name| requested.set(name));
            let model = gui::component::once::use_model(root.props.item);
            for seed in gui::testing::seeds(16, &[0, 1]) {
                let name = seed.to_string();
                selected.set(name.clone());
                assert_eq!(model.get().as_ref(), Some(&name));
                model.set("next".to_owned());
                assert_eq!(requested.get(), "next");
                assert_eq!(model.get(), Some(name));
            }
        });
        owner.dispose();
    }
}
