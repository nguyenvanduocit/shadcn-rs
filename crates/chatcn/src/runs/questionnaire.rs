//! Questionnaire: the agent's clarifying questions, one at a time. A question takes one choice, several (with an
//! Other the user types), or free text; Skip leaves one unanswered and Skip all dismisses the lot. A stepper and a
//! live "1 of 3" counter show where you are; a summary step lists every answer before sending. Once sent
//! (`submitted`), the card folds into a read-only list of the answers.
//!
//! Keys: arrows move between choices, 1 to 9 pick one, Space picks the focused one, and Enter picks it or goes on
//! once the question is answered. In free text Shift+Enter is a new line, and Enter never fires while an input
//! method composes. A step changed by the pointer slides 8 px its way with a 180 ms fade (only the fade under
//! reduced motion); a step changed by the keyboard swaps at once. The card never takes focus on mount; focus
//! follows the step only when it was inside.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Calc, Callback, Computed, Div, Element, FocusHandle, Icon, Key, KeyEvent, Live, Model, NamedKey, Role,
    Signal, TextField, Toggled, div, icon, text, text_bound, text_input,
};

use crate::motion;
use crate::runs::parts::{Tone, act, key_cap};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a question takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum QuestionKind {
    /// One choice.
    #[default]
    Single,
    /// Any number of choices, and Other when the question allows it.
    Multi,
    /// Free text.
    Text,
}

/// A choice a question offers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct QuestionOption {
    /// Its id, what an answer holds.
    pub id: String,
    /// What it reads.
    pub label: String,
    /// A line under the label.
    pub description: Option<String>,
}

impl QuestionOption {
    setters!(description: Option<String>);

    /// Choice `id` reading `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
        }
    }
}

/// One question.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Question {
    /// Its id, the key of its answer.
    pub id: String,
    /// What it takes.
    pub kind: QuestionKind,
    /// The question.
    pub title: String,
    /// A line under it.
    pub description: Option<String>,
    /// Its choices (for single and multiple choice).
    pub options: Vec<QuestionOption>,
    /// Multiple choice: an Other choice the user types.
    pub allow_other: bool,
    /// Free text: the placeholder.
    pub placeholder: Option<String>,
    /// It cannot be skipped.
    pub required: bool,
}

impl Question {
    setters!(
        description: Option<String>,
        allow_other: bool,
        placeholder: Option<String>,
        required: bool,
    );

    /// A question `id` asking `title` that takes one of `options`.
    #[must_use]
    pub fn single(id: impl Into<String>, title: impl Into<String>, options: Vec<QuestionOption>) -> Self {
        Self {
            id: id.into(),
            kind: QuestionKind::Single,
            title: title.into(),
            options,
            ..Self::default()
        }
    }

    /// A question `id` asking `title` that takes any of `options`.
    #[must_use]
    pub fn multi(id: impl Into<String>, title: impl Into<String>, options: Vec<QuestionOption>) -> Self {
        Self {
            kind: QuestionKind::Multi,
            ..Self::single(id, title, options)
        }
    }

    /// A question `id` asking `title` that takes free text.
    #[must_use]
    pub fn free_text(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            kind: QuestionKind::Text,
            ..Self::single(id, title, Vec::new())
        }
    }
}

/// An answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The id of the one choice.
    Choice(String),
    /// The ids of the choices, in the question's order, and what Other holds while it is on.
    Choices {
        /// The choices picked.
        picked: Vec<String>,
        /// Other, while it is on.
        other: Option<String>,
    },
    /// Free text.
    Text(String),
    /// Skipped.
    Skipped,
}

impl Answer {
    /// It answers its question (a choice, a typed Other, text that is not blank).
    #[must_use]
    pub fn is_given(&self) -> bool {
        match self {
            Self::Choice(id) => !id.is_empty(),
            Self::Choices { picked, other } => {
                !picked.is_empty() || other.as_deref().is_some_and(|o| !o.trim().is_empty())
            }
            Self::Text(t) => !t.trim().is_empty(),
            Self::Skipped => false,
        }
    }
}

/// The answers by question id.
pub type QuestionnaireAnswers = BTreeMap<String, Answer>;

fn given(a: Option<&Answer>) -> bool {
    a.is_some_and(Answer::is_given)
}

/// `answer` to `question` as one readable line for the model: the choices' labels, the text, or Skipped.
#[must_use]
pub fn describe_answer(question: &Question, answer: Option<&Answer>) -> String {
    let label = |id: &str| {
        question
            .options
            .iter()
            .find(|o| o.id == id)
            .map_or_else(|| id.to_owned(), |o| o.label.clone())
    };
    match answer {
        Some(Answer::Choice(id)) if !id.is_empty() => label(id),
        Some(Answer::Choices { picked, other }) => {
            let mut said: Vec<String> = question
                .options
                .iter()
                .filter(|o| picked.contains(&o.id))
                .map(|o| o.label.clone())
                .collect();
            if let Some(o) = other.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
                said.push(o.to_owned());
            }
            if said.is_empty() {
                "Skipped".to_owned()
            } else {
                said.join(", ")
            }
        }
        Some(Answer::Text(t)) if !t.trim().is_empty() => t.trim().to_owned(),
        _ => "Skipped".to_owned(),
    }
}

/// What the questionnaire asks.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuestionnaireProps {
    /// The questions, in order.
    pub questions: Vec<Question>,
    /// The header: A few questions before I add CSV export.
    pub title: String,
    /// The last button: Send answers.
    pub submit_label: String,
    /// Sent: the read-only list of answers.
    pub submitted: bool,
}

impl Default for QuestionnaireProps {
    fn default() -> Self {
        Self {
            questions: Vec::new(),
            title: "A few questions".to_owned(),
            submit_label: "Send answers".to_owned(),
            submitted: false,
        }
    }
}

impl QuestionnaireProps {
    setters!(questions: Vec<Question>, title: String, submit_label: String, submitted: bool);

    /// A questionnaire asking `questions`.
    #[must_use]
    pub fn new(questions: Vec<Question>) -> Self {
        Self {
            questions,
            ..Self::default()
        }
    }
}

/// A questionnaire being built.
#[must_use]
pub struct Questionnaire {
    props: gui::value::Value<QuestionnaireProps>,
    value: Bind<QuestionnaireAnswers>,
    on_submit: Option<Callback<QuestionnaireAnswers>>,
    on_dismiss: Option<Callback<()>>,
}

/// A questionnaire on `props` (a value, or a closure that reads them), its own answers until bound.
pub fn questionnaire<M>(props: impl IntoValue<QuestionnaireProps, M>) -> Questionnaire {
    Questionnaire {
        props: props.into_value(),
        value: Bind::default_value(QuestionnaireAnswers::new()),
        on_submit: None,
        on_dismiss: None,
    }
}

impl Questionnaire {
    /// Keep the answers in `model`.
    pub fn model(mut self, model: impl Into<Model<QuestionnaireAnswers>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// Show `value` as the answers (the caller keeps them through `on_value_change`).
    pub fn value<M>(mut self, value: impl IntoValue<QuestionnaireAnswers, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// Start from `answers`, kept here.
    pub fn default_value(mut self, answers: QuestionnaireAnswers) -> Self {
        self.value = self.value.with_default(answers);
        self
    }

    /// Hears every change to the answers.
    pub fn on_value_change(mut self, f: impl Into<Callback<QuestionnaireAnswers>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Hears the answers sent from the summary step.
    pub fn on_submit(mut self, f: impl Fn(QuestionnaireAnswers) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Hears Skip all, which shows while this is set.
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |()| f()));
        self
    }
}

/// How the step last changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moved {
    by_key: bool,
    forward: bool,
    focus: bool,
}

/// Where the questionnaire is: a question, held by its id (and its place when set, for when it goes), so
/// questions added or removed before it don't move it; or the summary.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    At(String, usize),
    Review,
}

/// The questionnaire's state. `Copy`.
#[derive(Clone, Copy)]
struct Quiz {
    c: ChatcnHandle,
    data: Computed<QuestionnaireProps>,
    answers: once::UseModel<QuestionnaireAnswers>,
    step: Signal<Step>,
    moved: Signal<Moved>,
    submit: Signal<Option<Callback<QuestionnaireAnswers>>>,
    dismiss: Signal<Option<Callback<()>>>,
    card: Interaction,
}

impl Quiz {
    fn count(self) -> usize {
        self.data.with(|p| p.questions.len())
    }

    fn answer(self, id: &str) -> Option<Answer> {
        self.answers.with(|a| a.get(id).cloned()).flatten()
    }

    fn put(self, id: &str, answer: Answer) {
        let mut all = self.answers.get_untracked().unwrap_or_default();
        all.insert(id.to_owned(), answer);
        self.answers.set(all);
    }

    /// The step's place (tracked): the question it holds, where it was if that question went (clamped), or the
    /// summary past the last.
    fn at(self) -> usize {
        self.step.with(|s| match s {
            Step::Review => self.count(),
            Step::At(id, was) => self
                .data
                .with(|p| p.questions.iter().position(|x| x.id == *id))
                .unwrap_or_else(|| (*was).min(self.count())),
        })
    }

    /// The question on the step, while it is one (not the summary).
    fn current(self) -> Option<Question> {
        let at = self.at();
        self.data.with(|p| p.questions.get(at).cloned())
    }

    fn go(self, to: usize, by_key: bool) {
        let from = gui::untrack(|| self.at());
        if to == from {
            return;
        }
        let focus = gui::untrack(|| self.card.focus_within());
        self.moved.set(Moved {
            by_key,
            forward: to > from,
            focus,
        });
        let step = self
            .data
            .with_untracked(|p| p.questions.get(to).map(|x| Step::At(x.id.clone(), to)))
            .unwrap_or(Step::Review);
        self.step.set(step);
    }

    fn next(self, by_key: bool) {
        let n = gui::untrack(|| self.count());
        self.go(gui::untrack(|| self.at()).saturating_add(1).min(n), by_key);
    }

    /// Skip the question on the step, unless it is required.
    fn skip(self, by_key: bool) {
        if let Some(q) = gui::untrack(|| self.current()) {
            if q.required {
                return;
            }
            self.put(&q.id, Answer::Skipped);
        }
        self.next(by_key);
    }

    /// The step of the first required question not answered (tracked).
    fn missing(self) -> Option<usize> {
        self.data.with(|p| {
            p.questions
                .iter()
                .position(|x| x.required && !given(self.answer(&x.id).as_ref()))
        })
    }

    /// Send the answers: the one gate for every way to send. A required question not answered is shown instead.
    fn send(self, by_key: bool) {
        if let Some(at) = gui::untrack(|| self.missing()) {
            self.go(at, by_key);
            return;
        }
        let answers = self.answers.get_untracked().unwrap_or_default();
        if let Some(f) = self.submit.get_untracked() {
            let _ = f.call(answers);
        }
    }

    /// Pick (single) or toggle (multiple) choice `opt` of `q`.
    fn pick(self, q: &Question, opt: &str) {
        if q.kind == QuestionKind::Multi {
            let (mut picked, other) = match gui::untrack(|| self.answer(&q.id)) {
                Some(Answer::Choices { picked, other }) => (picked, other),
                _ => (Vec::new(), None),
            };
            if let Some(at) = picked.iter().position(|p| p == opt) {
                picked.remove(at);
            } else {
                picked.push(opt.to_owned());
            }
            self.put(&q.id, Answer::Choices { picked, other });
        } else {
            self.put(&q.id, Answer::Choice(opt.to_owned()));
        }
    }

    fn toggle_other(self, q: &Question) {
        let (picked, other) = match gui::untrack(|| self.answer(&q.id)) {
            Some(Answer::Choices { picked, other }) => (picked, other),
            _ => (Vec::new(), None),
        };
        let other = if other.is_some() { None } else { Some(String::new()) };
        self.put(&q.id, Answer::Choices { picked, other });
    }
}

impl IntoElement for Questionnaire {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            on_submit,
            on_dismiss,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let quiz = Quiz {
                c,
                data,
                answers: once::use_model(value),
                step: Signal::new(Step::At(
                    data.with_untracked(|p| p.questions.first().map(|x| x.id.clone()).unwrap_or_default()),
                    0,
                )),
                moved: Signal::new(Moved {
                    by_key: true,
                    forward: true,
                    focus: false,
                }),
                submit: Signal::new(on_submit),
                dismiss: Signal::new(on_dismiss),
                card: Interaction::new(),
            };
            div().child(show(move || data.with(|p| p.submitted), move || answered(quiz)).or_else(move || card(quiz)))
        })
        .into_element()
    }
}

/// The card: header, the step and the footer.
fn card(q: Quiz) -> Div {
    let c = q.c;
    div()
        .named("questionnaire")
        .role(Role::Group)
        .aria_label(move || Some(q.data.with(|p| p.title.clone())))
        .interaction(q.card)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .overflow(Overflow::Hidden)
        .on_key_down(move |ev| digit(q, ev))
        .child(header(q))
        .child(dynamic_view(
            move || (q.at(), q.data.with(|p| p.questions.clone())),
            move |(at, qs): &(usize, Vec<Question>)| {
                let (at, qs) = (*at, qs.clone());
                once::component(move || step_body(q, at, &qs)).into_element()
            },
        ))
        .child(footer(q))
}

/// 1 to 9 pick a choice of the question on the step.
fn digit(q: Quiz, ev: &KeyEvent) -> bool {
    let Key::Character(ch) = &ev.key else { return false };
    if ev.modifiers.primary() || ev.modifiers.alt {
        return false;
    }
    let Some(n) = ch
        .chars()
        .next()
        .and_then(|d| d.to_digit(10))
        .filter(|d| (1..=9).contains(d))
    else {
        return false;
    };
    let Some(question) = gui::untrack(|| q.current()) else {
        return false;
    };
    let Some(opt) = usize::try_from(n.saturating_sub(1))
        .ok()
        .and_then(|at| question.options.get(at))
    else {
        return false;
    };
    q.pick(&question, &opt.id.clone());
    true
}

/// The help glyph, the title, the live counter, the stepper and Skip all.
fn header(q: Quiz) -> Div {
    let c = q.c;
    let counter = move || {
        let (at, n) = (q.at(), q.count());
        if at < n {
            format!("{} of {n}", at.saturating_add(1))
        } else {
            "Review".to_owned()
        }
    };
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(44.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .child(
            div()
                .aria_hidden(true)
                .icon_size(14.0)
                .text_color(move || c.get().fg_muted)
                .child(icon(Icon::CircleHelp)),
        )
        .child(
            text_bound(move || q.data.with(|p| p.title.clone()))
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
                .nowrap(true)
                .truncate(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(
            text_bound(counter)
                .named("questionnaire-counter")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(move || Some(counter()))
                .text_size(11.0)
                .text_color(move || c.get().fg_subtle)
                .flex_shrink(0.0),
        )
        .child(dynamic_view(move || q.count(), move |n: &usize| stepper(q, *n)))
        .child(show(
            move || q.dismiss.with(Option::is_some),
            move || {
                act(q.c, "questionnaire-skip-all", Tone::Quiet, || false)
                    .text_size(12.0)
                    .padding_x(6.0)
                    .child(text("Skip all"))
                    .on_click(move |_| {
                        if let Some(f) = q.dismiss.get_untracked() {
                            let _ = f.call(());
                        }
                    })
            },
        ))
}

/// One segment per question: a button to its step, named for its place and whether it is answered.
fn stepper(q: Quiz, n: usize) -> Div {
    let c = q.c;
    (0..n).fold(
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .padding_x(4.0),
        |row, at| {
            let answered = move || {
                let id = q.data.with(|p| p.questions.get(at).map(|x| x.id.clone()));
                id.is_some_and(|id| given(q.answer(&id).as_ref()))
            };
            let here = move || q.at() == at;
            let i = Interaction::new();
            row.child(
                div()
                    .named("questionnaire-segment")
                    .role(Role::Button)
                    .interaction(i)
                    .focusable()
                    .aria_current(move || here().then_some(gui::AriaCurrent::Step))
                    .aria_label(move || {
                        Some(format!(
                            "Question {}{}",
                            at.saturating_add(1),
                            if answered() { ", answered" } else { "" }
                        ))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .width(20.0)
                    .height(16.0)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| q.go(at, false))
                    .child(
                        div()
                            .width(pct(100.0))
                            .height(2.0)
                            .radius(1.0)
                            .background(move || {
                                let t = c.get();
                                if here() {
                                    t.fg
                                } else if answered() {
                                    t.fg_subtle
                                } else {
                                    t.border_strong
                                }
                            })
                            .transition(Properties::COLORS)
                            .duration_ms(motion::FAST * 1000.0),
                    ),
            )
        },
    )
}

/// A step changed by the pointer slides 8 px its way with a 180 ms fade; under reduced motion only the fade.
fn slide(forward: bool) -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_x(Some(Calc::px(if forward { 8.0 } else { -8.0 })))
    };
    gui::Animation::new(vec![Keyframe::new(0.0, from)], motion::POPOVER, motion::EASE_OUT)
}

/// The question on step `at`, or the summary past the last.
fn step_body(q: Quiz, at: usize, qs: &[Question]) -> Div {
    let moved = q.moved.get_untracked();
    let first = FocusHandle::new();
    if moved.focus {
        gui::on_mounted(move || first.focus());
    }
    let body = match qs.get(at) {
        Some(question) => question_step(q, question, first),
        None => summary(q, qs, first),
    };
    if moved.by_key {
        body
    } else {
        body.animation(slide(moved.forward))
    }
}

fn question_step(q: Quiz, question: &Question, first: FocusHandle) -> Div {
    let c = q.c;
    div()
        .named("questionnaire-step")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding_x(14.0)
        .padding_top(4.0)
        .padding_bottom(12.0)
        .child(
            text(question.title.clone())
                .named("questionnaire-question")
                .role(Role::Heading)
                .text_size(15.0)
                .font_weight(500),
        )
        .when_some(question.description.clone(), |d, t| {
            d.child(
                text(t)
                    .text_size(13.0)
                    .line_height(LineHeight::Px(20.0))
                    .text_color(move || c.get().fg_muted),
            )
        })
        .child(match question.kind {
            QuestionKind::Text => free_text(q, question, first),
            QuestionKind::Single | QuestionKind::Multi => choices(q, question, first),
        })
}

/// The choices: a radio group (one) or a group of checkboxes (several, and Other).
fn choices(q: Quiz, question: &Question, first: FocusHandle) -> Div {
    let c = q.c;
    let multi = question.kind == QuestionKind::Multi;
    let other = multi && question.allow_other;
    let n = question.options.len().saturating_add(usize::from(other));
    let handles: Vec<FocusHandle> = (0..n)
        .map(|at| if at == 0 { first } else { FocusHandle::new() })
        .collect();
    let qid = question.id.clone();
    let none_picked = {
        let qid = qid.clone();
        move || !given(q.answer(&qid).as_ref())
    };
    let group = div()
        .named("questionnaire-choices")
        .role(if multi { Role::Group } else { Role::RadioGroup })
        .aria_label(question.title.clone())
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .margin_top(8.0)
        .margin_x(-6.0);
    let rows = question.options.iter().enumerate().fold(group, |group, (at, opt)| {
        let (qid, oid) = (qid.clone(), opt.id.clone());
        let on = move || match q.answer(&qid) {
            Some(Answer::Choice(id)) => id == oid,
            Some(Answer::Choices { picked, .. }) => picked.contains(&oid),
            _ => false,
        };
        let stop = {
            let (on, none) = (on.clone(), none_picked.clone());
            move || if multi { at == 0 } else { on() || (at == 0 && none()) }
        };
        let (pick_q, key_q, oid) = (question.clone(), question.clone(), opt.id.clone());
        let oid2 = oid.clone();
        let on_key = on.clone();
        let keys = handles.clone();
        group.child(
            choice_row(c, handles.get(at).copied().unwrap_or_default(), multi, on.clone())
                .tab_stop(stop)
                .aria_label(opt.label.clone())
                .when_some(opt.description.clone(), |d, t| d.aria_description(t))
                .on_click(move |_| q.pick(&pick_q, &oid))
                .on_key_down(move |ev| row_key(q, &key_q, &keys, at, ev, &on_key, &oid2))
                .child(key_cap(c, &at.saturating_add(1).to_string()).margin_top(1.0))
                .child(choice_words(c, &opt.label, opt.description.as_deref()))
                .child(indicator(c, multi, on)),
        )
    });
    if !other {
        return rows;
    }
    let at = n.saturating_sub(1);
    let on = { move || matches!(q.answer(&qid), Some(Answer::Choices { other: Some(_), .. })) };
    let (click_q, key_q) = (question.clone(), question.clone());
    let keys = handles.clone();
    let on_key = on.clone();
    let shown = on.clone();
    let field_q = question.clone();
    rows.child(
        choice_row(c, handles.get(at).copied().unwrap_or_default(), true, on.clone())
            .named("questionnaire-other-choice")
            .aria_label("Other")
            .on_click(move |_| q.toggle_other(&click_q))
            .on_key_down(move |ev| row_key(q, &key_q, &keys, at, ev, &on_key, ""))
            .child(key_cap(c, &n.to_string()).margin_top(1.0))
            .child(choice_words(c, "Other", None))
            .child(indicator(c, true, on)),
    )
    .child(show(shown, move || {
        let question = field_q.clone();
        once::component(move || other_field(q, &question))
    }))
}

/// A choice row: a radio button or a checkbox, its fill on hover and its focus ring.
fn choice_row(c: ChatcnHandle, focus: FocusHandle, multi: bool, on: impl Fn() -> bool + 'static) -> Div {
    let i = Interaction::new();
    div()
        .named("questionnaire-choice")
        .role(if multi { Role::CheckBox } else { Role::RadioButton })
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(12.0)
        .padding_x(6.0)
        .padding_y(8.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
}

fn choice_words(c: ChatcnHandle, label: &str, description: Option<&str>) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .child(text(label.to_owned()).text_size(14.0))
        .when_some(description.map(str::to_owned), |d, t| {
            d.child(text(t).text_size(12.0).text_color(move || c.get().fg_muted))
        })
}

/// The radio circle or the checkbox square; its fill grows over 150 ms.
fn indicator(c: ChatcnHandle, multi: bool, on: impl Fn() -> bool + Clone + 'static) -> Div {
    let (on2, on3) = (on.clone(), on.clone());
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(16.0)
        .margin_top(1.0)
        .radius(move || if multi { c.get().radius.xs } else { 8.0 })
        .border(1.0)
        .border_color(move || if on() { c.get().fg } else { c.get().border_strong })
        .background(move || (multi && on2()).then(|| c.get().fg))
        .text_color(move || c.get().bg)
        .icon_size(12.0)
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .child(show(on3, move || {
            if multi {
                div().animation(motion::swap_in(0.5)).child(icon(Icon::Check))
            } else {
                div()
                    .size(8.0)
                    .radius(4.0)
                    .background(move || c.get().fg)
                    .animation(motion::swap_in(0.5))
            }
        }))
}

/// Arrows move between the choices, Space picks the focused one, Enter picks it or goes on once answered.
fn row_key(
    q: Quiz,
    question: &Question,
    keys: &[FocusHandle],
    at: usize,
    ev: &KeyEvent,
    on: &dyn Fn() -> bool,
    id: &str,
) -> bool {
    let n = keys.len().max(1);
    let to = if ev.is(NamedKey::ArrowDown) {
        Some(at.saturating_add(1).checked_rem(n).unwrap_or(0))
    } else if ev.is(NamedKey::ArrowUp) {
        Some(at.checked_sub(1).unwrap_or(n.saturating_sub(1)))
    } else if ev.is(NamedKey::Home) {
        Some(0)
    } else if ev.is(NamedKey::End) {
        Some(n.saturating_sub(1))
    } else {
        None
    };
    if let Some(to) = to {
        if let Some(f) = keys.get(to) {
            f.focus();
        }
        return true;
    }
    let toggle = |q: Quiz| {
        if id.is_empty() {
            q.toggle_other(question);
        } else {
            q.pick(question, id);
        }
    };
    if ev.is(NamedKey::Space) {
        toggle(q);
        return true;
    }
    if ev.is(NamedKey::Enter) {
        let answered = gui::untrack(|| given(q.answer(&question.id).as_ref()));
        let single_here = question.kind == QuestionKind::Single && gui::untrack(on);
        if (question.kind == QuestionKind::Multi && answered) || single_here {
            q.next(true);
        } else {
            toggle(q);
        }
        return true;
    }
    false
}

/// What Other holds, typed while it is on.
fn other_field(q: Quiz, question: &Question) -> Div {
    let c = q.c;
    let now = match gui::untrack(|| q.answer(&question.id)) {
        Some(Answer::Choices { other: Some(o), .. }) => o,
        _ => String::new(),
    };
    let field = TextField::new(now);
    let id = question.id.clone();
    let _keep = gui::watch(
        move || field.text(),
        move |t, _| {
            let (picked, other) = match gui::untrack(|| q.answer(&id)) {
                Some(Answer::Choices { picked, other }) => (picked, other),
                _ => (Vec::new(), None),
            };
            if other.as_deref() != Some(t.as_str()) {
                q.put(
                    &id,
                    Answer::Choices {
                        picked,
                        other: Some(t.clone()),
                    },
                );
            }
        },
    );
    // Other set from outside (a controlled model) shows in the field.
    let id = question.id.clone();
    let _flow = gui::watch(
        move || match q.answer(&id) {
            Some(Answer::Choices { other: Some(o), .. }) => o,
            _ => String::new(),
        },
        move |t, _| {
            if field.with_value(|now| now != t) {
                field.set_text(t.clone());
            }
        },
    );
    gui::on_mounted(move || field.focus.focus());
    div().padding_left(36.0).padding_right(6.0).padding_bottom(4.0).child(
        field_box(c, text_input(&field))
            .named("questionnaire-other")
            .aria_label("Other")
            .placeholder("Type your own")
            .height(32.0)
            .on_key_down(move |ev| enter_goes_on(q, field, ev, "")),
    )
}

/// The free-text answer: Enter goes on once it holds something, Shift+Enter is a new line.
fn free_text(q: Quiz, question: &Question, first: FocusHandle) -> Div {
    let c = q.c;
    let now = match gui::untrack(|| q.answer(&question.id)) {
        Some(Answer::Text(t)) => t,
        _ => String::new(),
    };
    let field = TextField::new(now);
    let id = question.id.clone();
    let _keep = gui::watch(
        move || field.text(),
        move |t, _| {
            let held = gui::untrack(|| q.answer(&id));
            let same = matches!(&held, Some(Answer::Text(h)) if h == t);
            if !same && (!t.is_empty() || matches!(held, Some(Answer::Text(_)))) {
                q.put(&id, Answer::Text(t.clone()));
            }
        },
    );
    // A text answer set from outside (a controlled model) shows in the field.
    let id = question.id.clone();
    let _flow = gui::watch(
        move || match q.answer(&id) {
            Some(Answer::Text(t)) => t,
            _ => String::new(),
        },
        move |t, _| {
            if field.with_value(|now| now != t) {
                field.set_text(t.clone());
            }
        },
    );
    // A step that took focus gives it to the field.
    gui::on_mounted(move || {
        if first.is_focused() || gui::untrack(|| q.moved.get().focus) {
            field.focus.focus();
        }
    });
    let id = question.id.clone();
    div().margin_top(8.0).child(
        field_box(c, text_input(&field).multiline())
            .named("questionnaire-text")
            .aria_label(question.title.clone())
            .placeholder(
                question
                    .placeholder
                    .clone()
                    .unwrap_or_else(|| "Type your answer".to_owned()),
            )
            .min_height(72.0)
            .padding_y(8.0)
            .line_height(LineHeight::Px(20.0))
            .on_key_down(move |ev| enter_goes_on(q, field, ev, &id)),
    )
}

fn field_box(c: ChatcnHandle, input: gui::TextInput) -> gui::TextInput {
    input
        .width(pct(100.0))
        .padding_x(10.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg)
        .text_size(14.0)
        .placeholder_color(move || Some(c.get().fg_subtle))
}

/// Enter (not with Shift, not while an input method composes) goes on once the question is answered.
fn enter_goes_on(q: Quiz, field: TextField, ev: &KeyEvent, _id: &str) -> bool {
    if field.edit.with_untracked(|e| e.preedit().is_some()) {
        return ev.is(NamedKey::Enter);
    }
    if !ev.is(NamedKey::Enter) || ev.modifiers.shift || ev.modifiers.alt {
        return false;
    }
    let answered = gui::untrack(|| q.current().is_some_and(|x| given(q.answer(&x.id).as_ref())));
    if answered {
        q.next(true);
    }
    true
}

/// Every question and its answer, each a button back to its step.
fn summary(q: Quiz, qs: &[Question], first: FocusHandle) -> Div {
    let c = q.c;
    qs.iter().enumerate().fold(
        div()
            .named("questionnaire-summary")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .padding_x(8.0)
            .padding_bottom(10.0)
            .child(
                text("Check your answers")
                    .role(Role::Heading)
                    .text_size(15.0)
                    .font_weight(500)
                    .padding_x(6.0)
                    .padding_bottom(6.0),
            )
            .child(show(
                move || q.missing().is_some(),
                move || {
                    let n = move || q.missing().unwrap_or_default().saturating_add(1);
                    div().padding_x(6.0).padding_bottom(6.0).child(
                        act(c, "questionnaire-missing", Tone::Outline, || false)
                            .aria_label(move || Some(format!("Question {} needs an answer. Answer it", n())))
                            .icon_size(12.0)
                            .child(icon(Icon::CircleAlert))
                            .child(text_bound(move || format!("Question {} needs an answer", n())))
                            .on_click(move |_| {
                                if let Some(at) = gui::untrack(|| q.missing()) {
                                    q.go(at, false);
                                }
                            }),
                    )
                },
            )),
        |list, (at, question)| {
            let i = Interaction::new();
            let said = {
                let question = question.clone();
                move || describe_answer(&question, q.answer(&question.id).as_ref())
            };
            let skipped = {
                let id = question.id.clone();
                move || !given(q.answer(&id).as_ref())
            };
            let label = {
                let (title, said) = (question.title.clone(), said.clone());
                move || Some(format!("{title}: {}. Change", said()))
            };
            let row = div()
                .named("questionnaire-summary-row")
                .role(Role::Button)
                .interaction(i)
                .focusable()
                .aria_label(label)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_x(6.0)
                .padding_y(6.0)
                .radius(move || c.get().radius.md)
                .cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| q.go(at, false))
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        q.go(at, true);
                        return true;
                    }
                    false
                })
                .child(
                    text(question.title.clone())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    text_bound(said)
                        .text_size(14.0)
                        .text_color(move || if skipped() { c.get().fg_subtle } else { c.get().fg }),
                );
            list.child(if at == 0 { row.track_focus(first) } else { row })
        },
    )
}

/// The key hint, then Back, Skip and Next, or Send on the summary.
fn footer(q: Quiz) -> Div {
    let c = q.c;
    let on_question = move || q.current().is_some();
    let can_skip = move || q.current().is_some_and(|x| !x.required);
    let answered = move || q.current().is_some_and(|x| given(q.answer(&x.id).as_ref()));
    div()
        .named("questionnaire-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(44.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(dynamic_view(
            move || {
                q.current()
                    .map(|x| (x.kind, x.options.len().saturating_add(usize::from(x.allow_other))))
            },
            move |hint: &Option<(QuestionKind, usize)>| hint_of(c, *hint),
        ))
        .child(div().flex_grow(1.0))
        .child(show(
            move || q.at() > 0,
            move || {
                act(c, "questionnaire-back", Tone::Quiet, || false)
                    .child(text("Back"))
                    .on_click(move |_| q.go(gui::untrack(|| q.at()).saturating_sub(1), false))
            },
        ))
        .child(show(can_skip, move || {
            act(c, "questionnaire-skip", Tone::Quiet, || false)
                .child(text("Skip"))
                .on_click(move |_| q.skip(false))
        }))
        .child(
            show(on_question, move || {
                act(c, "questionnaire-next", Tone::Solid, || false)
                    .disabled(move || !answered())
                    .opacity(move || if answered() { 1.0 } else { 0.5 })
                    .child(text("Next"))
                    .child(key_cap(c, "\u{21b5}"))
                    .on_click(move |_| q.next(false))
            })
            .or_else(move || {
                act(c, "questionnaire-submit", Tone::Solid, || false)
                    .aria_label(move || Some(q.data.with(|p| p.submit_label.clone())))
                    .unavailable(move || q.missing().is_some())
                    .opacity(move || if q.missing().is_some() { 0.5 } else { 1.0 })
                    .child(text_bound(move || q.data.with(|p| p.submit_label.clone())))
                    .on_click(move |_| q.send(false))
                    .on_key_down(move |ev| {
                        // Unavailable, Enter and Space still reach it: they take you to what is missing.
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            q.send(true);
                            return true;
                        }
                        false
                    })
            }),
        )
}

fn hint_of(c: ChatcnHandle, hint: Option<(QuestionKind, usize)>) -> Div {
    let row = div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0);
    match hint {
        Some((QuestionKind::Text, _)) => row
            .child(key_cap(c, "Shift"))
            .child(key_cap(c, "\u{21b5}"))
            .child(text("for a new line")),
        Some((_, n)) if n > 0 => row
            .child(key_cap(c, "1"))
            .child(text("to"))
            .child(key_cap(c, &n.min(9).to_string()))
            .child(text("to pick")),
        _ => row,
    }
}

/// Sent: "Answered 2 of 3 questions" and each question with its answer, read only.
fn answered(q: Quiz) -> Div {
    let c = q.c;
    let tally = move || {
        let (k, n) = q.data.with(|p| {
            let k = p.questions.iter().filter(|x| given(q.answer(&x.id).as_ref())).count();
            (k, p.questions.len())
        });
        format!("Answered {k} of {n} question{}", if n == 1 { "" } else { "s" })
    };
    div()
        .named("questionnaire-answered")
        .role(Role::Group)
        .aria_label(move || Some(tally()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .text_size(13.0)
                .icon_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(div().aria_hidden(true).child(icon(Icon::Check)))
                .child(text_bound(tally)),
        )
        .child(dynamic_view(
            move || {
                (
                    q.data.with(|p| p.questions.clone()),
                    q.answers.get().unwrap_or_default(),
                )
            },
            move |(qs, all): &(Vec<Question>, QuestionnaireAnswers)| {
                qs.iter().fold(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .margin_left(5.0)
                        .padding_left(15.0)
                        .border_left(1.0)
                        .border_color(move || c.get().border),
                    |list, x| {
                        let a = all.get(&x.id);
                        let skipped = !given(a);
                        list.child(
                            div()
                                .named("questionnaire-answer")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .text_size(13.0)
                                .child(text(x.title.clone()).text_color(move || c.get().fg_muted))
                                .child(
                                    text(describe_answer(x, a))
                                        .text_color(move || if skipped { c.get().fg_muted } else { c.get().fg }),
                                ),
                        )
                    },
                )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_answer_reads_labels_in_the_question_order_with_other_last() {
        let q = Question::multi(
            "roles",
            "Which roles?",
            vec![
                QuestionOption::new("admin", "Admin"),
                QuestionOption::new("member", "Member"),
            ],
        )
        .allow_other(true);
        let a = Answer::Choices {
            picked: vec!["member".to_owned(), "admin".to_owned()],
            other: Some(" Billing viewer ".to_owned()),
        };
        assert_eq!(describe_answer(&q, Some(&a)), "Admin, Member, Billing viewer");
        assert_eq!(describe_answer(&q, Some(&Answer::Skipped)), "Skipped");
        assert_eq!(describe_answer(&q, None), "Skipped");
        let t = Question::free_text("notes", "Anything else?");
        assert_eq!(describe_answer(&t, Some(&Answer::Text("  ".to_owned()))), "Skipped");
        assert!(
            !Answer::Choices {
                picked: Vec::new(),
                other: Some(String::new())
            }
            .is_given()
        );
    }
}
