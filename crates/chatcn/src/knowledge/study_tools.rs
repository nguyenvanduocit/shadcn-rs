//! Flashcards, a quiz and a study guide made from the sources a person selected.

use std::collections::HashMap;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Key, KeyEvent, Keyed, Length, Live, NamedKey, Role,
    Signal, Toggled, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::notebook_parts::{col, row};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A source the study material was made from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StudySource {
    /// Unique id, cited by cards, questions and guide points.
    pub id: String,
    /// Title, the name of its citation buttons.
    pub title: String,
}

impl StudySource {
    /// A source.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// A flashcard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Flashcard {
    /// Unique id, reported with each grade.
    pub id: String,
    /// The prompt.
    pub front: String,
    /// The answer.
    pub back: String,
    /// The source id it came from.
    pub source: Option<String>,
}

impl Flashcard {
    /// A card.
    #[must_use]
    pub fn new(id: impl Into<String>, front: impl Into<String>, back: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            front: front.into(),
            back: back.into(),
            source: None,
        }
    }
    setters!(source: Option<String>);
}

/// A quiz question.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct QuizQuestion {
    /// Unique id.
    pub id: String,
    /// The question, the name of its answer group.
    pub question: String,
    /// The options, in order.
    pub options: Vec<String>,
    /// The index of the right option.
    pub answer: usize,
    /// Why the answer is right.
    pub explanation: String,
    /// The source id the answer comes from.
    pub source: Option<String>,
}

impl QuizQuestion {
    /// A question.
    #[must_use]
    pub fn new(id: impl Into<String>, question: impl Into<String>, options: Vec<String>, answer: usize) -> Self {
        Self {
            id: id.into(),
            question: question.into(),
            options,
            answer,
            explanation: String::new(),
            source: None,
        }
    }
    setters!(explanation: String, source: Option<String>);
}

/// A point of the study guide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuidePoint {
    /// The point.
    pub text: String,
    /// The source ids it cites.
    pub sources: Vec<String>,
}

impl GuidePoint {
    /// A point citing `sources`.
    #[must_use]
    pub fn new(text: impl Into<String>, sources: Vec<String>) -> Self {
        Self {
            text: text.into(),
            sources,
        }
    }
}

/// A section of the study guide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuideSection {
    /// Unique id.
    pub id: String,
    /// Heading.
    pub title: String,
    /// Its points.
    pub points: Vec<GuidePoint>,
}

impl GuideSection {
    /// A section.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, points: Vec<GuidePoint>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            points,
        }
    }
}

/// The open tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StudyTab {
    /// Flashcards.
    #[default]
    Cards,
    /// The quiz.
    Quiz,
    /// The study guide.
    Guide,
}

impl StudyTab {
    const ALL: [Self; 3] = [Self::Cards, Self::Quiz, Self::Guide];
    fn index(self) -> usize {
        match self {
            Self::Cards => 0,
            Self::Quiz => 1,
            Self::Guide => 2,
        }
    }
}

/// The request state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudyStatus {
    /// The material is here.
    #[default]
    Ready,
    /// The material is being written.
    Generating,
    /// Writing it failed.
    Error,
}

/// A grade given to a flashcard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudyGrade {
    /// Not recalled: the card comes back.
    Again,
    /// Recalled.
    Good,
}

/// Every string the study tools show.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StudyToolsLabels {
    /// The flashcards tab.
    pub cards: String,
    /// The quiz tab.
    pub quiz: String,
    /// The study guide tab.
    pub guide: String,
    /// The source count; `{n}` is replaced.
    pub from_sources: String,
    /// The hint on a card's front.
    pub show_answer: String,
    /// The Again button.
    pub again: String,
    /// The Good button.
    pub good: String,
    /// Before the answer in a flipped card's name.
    pub answer: String,
    /// The progress of the Again deck; `{i}` and `{n}` are replaced.
    pub again_deck: String,
    /// The deck's progress; `{i}` and `{n}` are replaced.
    pub card_of: String,
    /// When the deck is done.
    pub deck_done: String,
    /// Start the deck again.
    pub study_again: String,
    /// The quiz progress; `{i}` and `{n}` are replaced.
    pub question_of: String,
    /// Check the picked answer.
    pub check: String,
    /// Go to the next question.
    pub next: String,
    /// A right answer.
    pub correct: String,
    /// A wrong answer.
    pub incorrect: String,
    /// The score at the end; `{right}` and `{n}` are replaced.
    pub score: String,
    /// Start the quiz again.
    pub retake: String,
    /// Before a cited source's title.
    pub source: String,
    /// Nothing selected yet.
    pub no_sources: String,
    /// While writing; `{what}` and `{n}` are replaced.
    pub generating: String,
    /// The error when none is given.
    pub error: String,
    /// The retry button.
    pub retry: String,
    /// A tab with nothing in it.
    pub empty: String,
}

impl Default for StudyToolsLabels {
    fn default() -> Self {
        Self {
            cards: "Flashcards".into(),
            quiz: "Quiz".into(),
            guide: "Study guide".into(),
            from_sources: "From {n} sources".into(),
            show_answer: "Show answer".into(),
            again: "Again".into(),
            good: "Good".into(),
            answer: "Answer".into(),
            again_deck: "Again · {i} of {n}".into(),
            card_of: "{i} of {n}".into(),
            deck_done: "Deck done. Every card is marked good.".into(),
            study_again: "Study again".into(),
            question_of: "Question {i} of {n}".into(),
            check: "Check answer".into(),
            next: "Next question".into(),
            correct: "Correct.".into(),
            incorrect: "Not quite.".into(),
            score: "You answered {right} of {n} right.".into(),
            retake: "Take the quiz again".into(),
            source: "Source".into(),
            no_sources: "Select at least one source to make flashcards, a quiz and a study guide.".into(),
            generating: "Writing {what} from {n} sources".into(),
            error: "The study material could not be written.".into(),
            retry: "Generate again".into(),
            empty: "Nothing here yet.".into(),
        }
    }
}

impl StudyToolsLabels {
    fn tab(&self, tab: StudyTab) -> String {
        match tab {
            StudyTab::Cards => self.cards.clone(),
            StudyTab::Quiz => self.quiz.clone(),
            StudyTab::Guide => self.guide.clone(),
        }
    }
}

/// The study material and its request state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StudyToolsProps {
    /// The selected sources; none shows how to start.
    pub sources: Vec<StudySource>,
    /// The flashcards.
    pub flashcards: Vec<Flashcard>,
    /// The quiz.
    pub quiz: Vec<QuizQuestion>,
    /// The study guide.
    pub guide: Vec<GuideSection>,
    /// The request state.
    pub status: StudyStatus,
    /// The error when [`StudyStatus::Error`].
    pub error: Option<String>,
    /// Every string.
    pub labels: StudyToolsLabels,
}

impl StudyToolsProps {
    setters!(
        sources: Vec<StudySource>, flashcards: Vec<Flashcard>, quiz: Vec<QuizQuestion>, guide: Vec<GuideSection>,
        status: StudyStatus, error: Option<String>, labels: StudyToolsLabels,
    );
}

/// Study tools being built.
#[must_use]
pub struct StudyTools {
    props: gui::value::Value<StudyToolsProps>,
    tab: Bind<StudyTab>,
    on_retry: Option<Callback<()>>,
    on_review: Option<Callback<(String, StudyGrade)>>,
    on_cite: Option<Callback<String>>,
}

/// Study the selected sources with flashcards, a quiz and a guide.
pub fn study_tools<M>(props: impl IntoValue<StudyToolsProps, M>) -> StudyTools {
    StudyTools {
        props: props.into_value(),
        tab: Bind::default_value(StudyTab::Cards),
        on_retry: None,
        on_review: None,
        on_cite: None,
    }
}

impl StudyTools {
    /// Bind the open tab.
    pub fn tab(mut self, model: impl Into<gui::Model<StudyTab>>) -> Self {
        self.tab = self.tab.with_model(model);
        self
    }
    /// The tab open at first, kept by the element.
    pub fn default_tab(mut self, tab: StudyTab) -> Self {
        self.tab = self.tab.with_default(tab);
        self
    }
    /// Hear tab changes.
    pub fn on_tab_change(mut self, f: impl Fn(StudyTab) + 'static) -> Self {
        self.tab = self.tab.on_change(f);
        self
    }
    /// Ask to write the material again after an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
    /// Hear each grade: the card id and the grade, for spaced repetition.
    pub fn on_review(mut self, f: impl Fn(String, StudyGrade) + 'static) -> Self {
        self.on_review = Some(Callback::new(move |(id, grade)| f(id, grade)));
        self
    }
    /// Open a cited source by id.
    pub fn on_cite(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_cite = Some(Callback::new(f));
        self
    }
}

fn fill(template: &str, pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .fold(template.to_owned(), |text, (key, value)| text.replace(key, value))
}

/// The flashcard deck's place: the deck (ids; none means every card), the current card by id (none means the
/// first), the index it had when it became current (where the deck goes on if that card leaves the data), whether
/// the deck is finished, and the cards marked Again for the next short deck.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Deck {
    ids: Option<Vec<String>>,
    at: Option<String>,
    pos: usize,
    finished: bool,
    again: Vec<String>,
    round: u32,
}

/// The quiz's place: the current question by id (none means the first), the locked picks by question id and the
/// pending pick with the question it was made on (so it never carries to another question).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Quiz {
    at: Option<String>,
    locked: HashMap<String, usize>,
    pick: Option<(String, usize)>,
    finished: bool,
}

#[derive(Clone, Copy)]
struct Kit {
    data: Computed<StudyToolsProps>,
    c: ChatcnHandle,
}

impl IntoElement for StudyTools {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let tab = once::use_model(self.tab.clone());
            let c = use_chatcn();
            let kit = Kit { data, c };
            let shown = Computed::new(move || tab.get().unwrap_or_default());
            let handles = [FocusHandle::new(), FocusHandle::new(), FocusHandle::new()];
            let deck = Signal::new(Deck::default());
            let quiz = Signal::new(Quiz::default());
            let on_retry = self.on_retry;
            let on_review = self.on_review;
            let on_cite = self.on_cite;
            let tab_button = move |which: StudyTab| {
                let i = Interaction::new();
                let handle = handles.get(which.index()).copied().unwrap_or_default();
                div()
                    .named("study-tools-tab")
                    .interaction(i)
                    .track_focus(handle)
                    .role(Role::Tab)
                    .focusable()
                    .tab_stop(move || shown.get() == which)
                    .aria_selected(move || Some(shown.get() == which))
                    .aria_label(move || Some(data.with(|p| p.labels.tab(which))))
                    .height(28.0)
                    .padding_x(10.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.md)
                    .text_size(13.0)
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .background(move || (shown.get() == which).then(|| c.get().fill))
                    .text_color(move || {
                        if shown.get() == which || i.hovered() {
                            c.get().fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| tab.set(which))
                    .child(text_bound(move || data.with(|p| p.labels.tab(which))).aria_hidden(true))
            };
            let header = row(4.0)
                .padding_x(12.0)
                .height(48.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    row(2.0)
                        .named("study-tools-tabs")
                        .role(Role::TabList)
                        .flex_grow(1.0)
                        .on_key_down(move |ev: &KeyEvent| {
                            let at = shown.get_untracked().index();
                            let to = match &ev.key {
                                Key::Named(NamedKey::ArrowRight) => at.saturating_add(1) % 3,
                                Key::Named(NamedKey::ArrowLeft) => at.checked_sub(1).unwrap_or(2),
                                Key::Named(NamedKey::Home) => 0,
                                Key::Named(NamedKey::End) => 2,
                                _ => return false,
                            };
                            if let (Some(which), Some(handle)) = (StudyTab::ALL.get(to), handles.get(to)) {
                                tab.set(*which);
                                handle.focus();
                            }
                            true
                        })
                        .children(StudyTab::ALL.map(tab_button)),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| fill(&p.labels.from_sources, &[("{n}", p.sources.len().to_string())]))
                    })
                    .named("study-tools-count")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                );
            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            enum Body {
                Empty,
                Generating,
                Error,
                Ready(StudyTab),
            }
            let body = Computed::new(move || {
                data.with(|p| {
                    if p.sources.is_empty() {
                        Body::Empty
                    } else {
                        match p.status {
                            StudyStatus::Generating => Body::Generating,
                            StudyStatus::Error => Body::Error,
                            StudyStatus::Ready => Body::Ready(shown.get()),
                        }
                    }
                })
            });
            div()
                .named("study-tools")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(Length::Fraction(1.0))
                .max_width(576.0)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.xl)
                .overflow(Overflow::Hidden)
                .child(header)
                .child(dynamic_view(
                    move || body.get(),
                    move |b| match b {
                        Body::Empty => text_bound(move || data.with(|p| p.labels.no_sources.clone()))
                            .named("study-tools-empty")
                            .padding(48.0)
                            .text_size(13.0)
                            .text_align(TextAlign::Center)
                            .text_color(move || c.get().fg_muted)
                            .into_element(),
                        Body::Generating => generating(kit, shown).into_element(),
                        Body::Error => error(kit, on_retry.clone()).into_element(),
                        Body::Ready(StudyTab::Cards) => cards(kit, deck, on_review.clone()).into_element(),
                        Body::Ready(StudyTab::Quiz) => quiz_panel(kit, quiz, on_cite.clone()).into_element(),
                        Body::Ready(StudyTab::Guide) => guide(kit, on_cite.clone()).into_element(),
                    },
                ))
        })
        .into_element()
    }
}

fn generating(kit: Kit, shown: Computed<StudyTab>) -> Div {
    let Kit { data, c } = kit;
    col(12.0)
        .named("study-tools-generating")
        .padding(20.0)
        .role(Role::Status)
        .aria_live(Live::Polite)
        .child(
            text_bound(move || {
                data.with(|p| {
                    let what = p.labels.tab(shown.get()).to_lowercase();
                    fill(
                        &p.labels.generating,
                        &[("{what}", what), ("{n}", p.sources.len().to_string())],
                    )
                })
            })
            .text_size(13.0)
            .text_color(move || c.get().fg_muted),
        )
        .children([0.72_f32, 0.88, 0.6].map(|w| shadcn::skeleton().height(12.0).width(Length::Fraction(w))))
}

fn error(kit: Kit, on_retry: Option<Callback<()>>) -> Div {
    let Kit { data, c } = kit;
    let can = on_retry.is_some();
    col(12.0)
        .named("study-tools-error")
        .padding(20.0)
        .child(
            row(8.0)
                .role(Role::Alert)
                .child(
                    icon(Icon::CircleAlert)
                        .size(14.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.red.fg),
                )
                .child(
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_else(|| p.labels.error.clone())))
                        .text_size(13.0)
                        .text_color(move || c.get().fg),
                ),
        )
        .child(show(
            move || can,
            move || {
                let on_retry = on_retry.clone();
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("study-tools-retry")
                        .child(icon(Icon::RotateCcw).size(14.0).aria_hidden(true))
                        .child(text_bound(move || data.with(|p| p.labels.retry.clone())))
                        .on_click(move |_| {
                            if let Some(f) = &on_retry {
                                let _called = f.call(());
                            }
                        }),
                )
            },
        ))
}

/// A key hint beside a button label.
fn hint(c: ChatcnHandle, key: &'static str) -> Div {
    div()
        .padding_x(4.0)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || c.get().border)
        .text_size(11.0)
        .text_color(move || c.get().fg_muted)
        .aria_hidden(true)
        .child(text(key))
}

fn cards(kit: Kit, deck: Signal<Deck>, on_review: Option<Callback<(String, StudyGrade)>>) -> Div {
    let Kit { data, c } = kit;
    let flipped = Signal::new(false);
    let animate = Signal::new(false);
    let card_focus = FocusHandle::new();
    // The deck as it stands: its ids kept to cards that still exist, so cards removed from the data drop out.
    let ids = Computed::new(move || {
        let all: Vec<String> = data.with(|p| p.flashcards.iter().map(|f| f.id.clone()).collect());
        deck.with(|d| match &d.ids {
            Some(ids) => ids.iter().filter(|id| all.contains(id)).cloned().collect(),
            None => all,
        })
    });
    // The current card's index: found by its id; if it left the data, the card that took its place; past the end
    // once the deck is finished.
    let pos = Computed::new(move || {
        deck.with(|d| {
            ids.with(|ids| {
                if d.finished {
                    return ids.len();
                }
                d.at.as_ref()
                    .and_then(|at| ids.iter().position(|id| id == at))
                    .unwrap_or_else(|| d.pos.min(ids.len()))
            })
        })
    });
    // While the current card is in the deck, its fallback index follows it (cards before it may leave), so the
    // card that takes its place when it leaves is the one after it.
    let _track = gui::watch(
        move || pos.get(),
        move |&now, _| {
            let found = deck.with_untracked(|d| {
                !d.finished
                    && d.pos != now
                    && d.at
                        .as_ref()
                        .is_some_and(|at| ids.with_untracked(|ids| ids.get(now) == Some(at)))
            });
            if found {
                deck.update(|d| d.pos = now);
            }
        },
    );
    let card = Computed::new(move || {
        let id = ids.with(|ids| ids.get(pos.get()).cloned());
        id.and_then(|id| data.with(|p| p.flashcards.iter().find(|f| f.id == id).cloned()))
    });
    // Another card in front (graded, or the data changed under it) always shows its front first.
    let _unflip = gui::watch(
        move || card.with(|f| f.as_ref().map(|f| f.id.clone())),
        move |_, _| {
            if flipped.get_untracked() {
                flipped.set(false);
            }
        },
    );
    let flip = move |animated: bool| {
        if card.get_untracked().is_none() {
            return;
        }
        animate.set(animated && !motion::reduced());
        flipped.update(|f| *f = !*f);
    };
    let grade = std::rc::Rc::new(move |g: StudyGrade| {
        if !flipped.get_untracked() {
            return;
        }
        let Some(current) = card.get_untracked() else { return };
        let now = ids.get_untracked();
        let next = pos.get_untracked().saturating_add(1);
        deck.update(|d| {
            if g == StudyGrade::Again {
                d.again.push(current.id.clone());
            }
            if next < now.len() {
                d.at = now.get(next).cloned();
                d.pos = next;
            } else if !d.again.is_empty() {
                let again = std::mem::take(&mut d.again);
                d.at = again.first().cloned();
                d.ids = Some(again);
                d.pos = 0;
                d.round = d.round.saturating_add(1);
            } else {
                d.finished = true;
            }
        });
        animate.set(false);
        flipped.set(false);
        // Told after the deck moved on, so a handler that panics cannot report the same card twice.
        if let Some(f) = &on_review {
            let _called = f.call((current.id, g));
        }
    });
    let keys_grade = grade.clone();
    let grade_button = move |g: StudyGrade, key: &'static str| {
        let i = Interaction::new();
        let (grade, key_grade) = (grade.clone(), grade.clone());
        let name = if g == StudyGrade::Again {
            "study-tools-again"
        } else {
            "study-tools-good"
        };
        row(6.0)
            .named(name)
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .unavailable(move || !flipped.get())
            .aria_label(move || {
                Some(data.with(|p| {
                    if g == StudyGrade::Again {
                        p.labels.again.clone()
                    } else {
                        p.labels.good.clone()
                    }
                }))
            })
            .height(28.0)
            .padding_x(10.0)
            .radius(move || c.get().radius.sm)
            .border(1.0)
            .border_color(move || {
                if g == StudyGrade::Again {
                    c.get().border
                } else {
                    gui::Color::TRANSPARENT
                }
            })
            .text_size(13.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .opacity(move || if flipped.get() { 1.0 } else { 0.5 })
            .background(move || (i.hovered() && flipped.get()).then(|| c.get().fill_hover))
            .text_color(move || c.get().fg)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| grade(g))
            .on_key_down(move |ev: &KeyEvent| {
                if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                    key_grade(g);
                    return true;
                }
                false
            })
            .child(
                text_bound(move || {
                    data.with(|p| {
                        if g == StudyGrade::Again {
                            p.labels.again.clone()
                        } else {
                            p.labels.good.clone()
                        }
                    })
                })
                .aria_hidden(true),
            )
            .child(hint(c, key))
    };
    let face = move |back: bool| {
        let el = col(10.0)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .flex_grow(1.0)
            .child(
                text_bound(move || {
                    card.with(|f| f.as_ref().map(|f| if back { f.back.clone() } else { f.front.clone() }))
                        .unwrap_or_default()
                })
                .named(if back { "study-tools-back" } else { "study-tools-front" })
                .text_size(if back { 16.0 } else { 18.0 })
                .font_weight(if back { 400 } else { 600 })
                .text_align(TextAlign::Center)
                .text_color(move || c.get().fg),
            )
            .child(if back {
                div()
            } else {
                row(6.0)
                    .child(
                        text_bound(move || data.with(|p| p.labels.show_answer.clone()))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(hint(c, "Space"))
            });
        if gui::untrack(|| animate.get()) {
            el.animation(motion::swap_in(0.92).duration(motion::PANEL))
        } else {
            el
        }
    };
    // No card in front while there are cards: the deck is finished, or every card of an Again deck left the data.
    let done = Computed::new(move || card.with(Option::is_none) && data.with(|p| !p.flashcards.is_empty()));
    col(16.0)
        .named("study-tools-cards")
        .padding(20.0)
        .on_key_down(move |ev: &KeyEvent| match &ev.key {
            Key::Character(ch) if ch.as_str() == "1" => {
                keys_grade(StudyGrade::Again);
                true
            }
            Key::Character(ch) if ch.as_str() == "2" => {
                keys_grade(StudyGrade::Good);
                true
            }
            _ => false,
        })
        .child(row(4.0).named("study-tools-progress").child(each(
            move || ids.get(),
            Clone::clone,
            move |seg| {
                div()
                    .named("study-tools-segment")
                    .height(3.0)
                    .flex_grow(1.0)
                    .radius(2.0)
                    .background(move || {
                        let t = c.get();
                        if seg.index() <= pos.get() { t.fg_muted } else { t.fill }
                    })
                    .transition(Properties::BACKGROUND)
                    .duration_ms(motion::FAST * 1000.0)
            },
        )))
        .child(show(
            move || done.get(),
            move || {
                col(12.0)
                    .named("study-tools-done")
                    .align_items(Align::Center)
                    .padding(32.0)
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .child(
                        text_bound(move || data.with(|p| p.labels.deck_done.clone()))
                            .text_size(14.0)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("study-tools-restart")
                            .child(text_bound(move || data.with(|p| p.labels.study_again.clone())))
                            .on_click(move |_| {
                                deck.set(Deck::default());
                                flipped.set(false);
                            }),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.flashcards.is_empty()),
            move || {
                text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("study-tools-none")
                    .padding(32.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || card.with(Option::is_some),
            move || {
                let i = Interaction::new();
                col(0.0)
                    .named("study-tools-card")
                    .interaction(i)
                    .track_focus(card_focus)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || Some(flipped.get()))
                    .aria_label(move || {
                        let label = data.with(|p| p.labels.answer.clone());
                        card.with(|f| {
                            f.as_ref().map(|f| {
                                if flipped.get() {
                                    format!("{}. {label}: {}", f.front, f.back)
                                } else {
                                    f.front.clone()
                                }
                            })
                        })
                    })
                    .min_height(220.0)
                    .padding(24.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| flip(true))
                    .on_key_down(move |ev: &KeyEvent| {
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            flip(false);
                            return true;
                        }
                        false
                    })
                    .child(dynamic_view(move || flipped.get(), move |back: &bool| face(*back)))
            },
        ))
        .child(show(
            move || card.with(Option::is_some),
            move || {
                row(8.0)
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                let template = if deck.with(|d| d.round) > 0 {
                                    &p.labels.again_deck
                                } else {
                                    &p.labels.card_of
                                };
                                fill(
                                    template,
                                    &[
                                        ("{i}", pos.get().saturating_add(1).to_string()),
                                        ("{n}", ids.with(Vec::len).to_string()),
                                    ],
                                )
                            })
                        })
                        .named("study-tools-position")
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                    )
                    .child(grade_button(StudyGrade::Again, "1"))
                    .child(grade_button(StudyGrade::Good, "2"))
            },
        ))
}

fn cite_button(kit: Kit, id: String, on_cite: Option<Callback<String>>) -> Div {
    let Kit { data, c } = kit;
    let i = Interaction::new();
    let (name_id, number_id) = (id.clone(), id.clone());
    let cite = move || {
        if let Some(f) = &on_cite {
            let _called = f.call(id.clone());
        }
    };
    let press = cite.clone();
    div()
        .named("study-tools-cite")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || {
            data.with(|p| {
                let title = p.sources.iter().find(|s| s.id == name_id).map(|s| s.title.clone());
                let number = source_number(&p.sources, &name_id).unwrap_or_default();
                Some(format!("{} {number}: {}", p.labels.source, title.unwrap_or_default()))
            })
        })
        .padding_x(4.0)
        .radius(move || c.get().radius.xs)
        .background(move || if i.hovered() { c.get().fill_hover } else { c.get().fill })
        .text_size(11.0)
        .tabular_nums(true)
        .cursor(Cursor::Pointer)
        .text_color(move || c.get().fg_muted)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| cite())
        .on_key_down(move |ev: &KeyEvent| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                press();
                return true;
            }
            false
        })
        .child(
            text_bound(move || data.with(|p| source_number(&p.sources, &number_id).unwrap_or_default().to_string()))
                .aria_hidden(true),
        )
}

/// The 1-based number of source `id` in the sources list.
fn source_number(sources: &[StudySource], id: &str) -> Option<usize> {
    sources.iter().position(|s| s.id == id).map(|i| i.saturating_add(1))
}

fn quiz_panel(kit: Kit, quiz: Signal<Quiz>, on_cite: Option<Callback<String>>) -> Div {
    let Kit { data, c } = kit;
    let options_focus = Keyed::<usize, FocusHandle>::new();
    let at = Computed::new(move || {
        let wanted = quiz.with(|q| q.at.clone());
        data.with(|p| {
            wanted
                .and_then(|id| p.quiz.iter().position(|q| q.id == id))
                .or_else(|| (!p.quiz.is_empty()).then_some(0))
        })
    });
    let question = Computed::new(move || at.get().and_then(|i| data.with(|p| p.quiz.get(i).cloned())));
    let locked = Computed::new(move || {
        question
            .with(|q| q.as_ref().map(|q| q.id.clone()))
            .and_then(|id| quiz.with(|s| s.locked.get(&id).copied()))
    });
    // The pending pick, only if it was made on the question shown.
    let picked = Computed::new(move || {
        let id = question.with(|q| q.as_ref().map(|q| q.id.clone()));
        quiz.with(|s| s.pick.as_ref().filter(|(q, _)| Some(q) == id.as_ref()).map(|(_, i)| *i))
    });
    let pick = move |i: usize| {
        if locked.get_untracked().is_some() {
            return;
        }
        let Some(id) = question.with_untracked(|q| q.as_ref().map(|q| q.id.clone())) else {
            return;
        };
        quiz.update(|q| q.pick = Some((id, i)));
    };
    let check = move || {
        let Some(q) = question.get_untracked() else { return };
        quiz.update(|s| {
            if s.locked.contains_key(&q.id) {
                return;
            }
            if let Some((on, p)) = s.pick.take()
                && on == q.id
            {
                s.locked.insert(q.id.clone(), p);
            }
        });
    };
    let next = move || {
        let Some(i) = at.get_untracked() else { return };
        let next_id = data.with_untracked(|p| p.quiz.get(i.saturating_add(1)).map(|q| q.id.clone()));
        quiz.update(|s| {
            s.pick = None;
            match next_id {
                Some(id) => s.at = Some(id),
                None => s.finished = true,
            }
        });
    };
    let score = Computed::new(move || {
        data.with(|p| {
            quiz.with(|s| {
                p.quiz
                    .iter()
                    .filter(|q| s.locked.get(&q.id).is_some_and(|pick| *pick == q.answer))
                    .count()
            })
        })
    });
    let finished = Computed::new(move || quiz.with(|s| s.finished));
    let option_row = move |opt: gui::component::Row<(usize, String), usize>| {
        let i = Interaction::new();
        let index = opt.key();
        let focus = options_focus.hold(&index, FocusHandle::new);
        let state = move || {
            let answer = question.with(|q| q.as_ref().map(|q| q.answer));
            let picked = picked.get();
            match locked.get() {
                Some(_) if Some(index) == answer => (true, Some(true)),
                Some(choice) if choice == index => (true, Some(false)),
                Some(_) => (false, None),
                None => (picked == Some(index), None),
            }
        };
        row(12.0)
            .named("study-tools-option")
            .interaction(i)
            .track_focus(focus)
            .role(Role::RadioButton)
            .focusable()
            .tab_stop(move || {
                let chosen = locked.get().or_else(|| picked.get());
                chosen.map_or(index == 0, |chosen| chosen == index)
            })
            .aria_checked(move || {
                Some(if picked.get() == Some(index) || locked.get() == Some(index) {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .unavailable(move || locked.get().is_some())
            .aria_label(move || Some(opt.with_item(|(_, o)| o.clone())))
            .padding_x(12.0)
            .padding_y(10.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || {
                let t = c.get();
                match state() {
                    (_, Some(true)) => t.status.green.fg,
                    (_, Some(false)) => t.status.red.fg,
                    (true, None) => t.fg_muted,
                    _ => t.border,
                }
            })
            .background(move || (i.hovered() && locked.get().is_none()).then(|| c.get().fill_hover))
            .cursor(Cursor::Pointer)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| pick(index))
            .on_key_down(move |ev: &KeyEvent| {
                if ev.is(NamedKey::Space) {
                    pick(index);
                    return true;
                }
                false
            })
            .child(
                div()
                    .size(20.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(10.0)
                    .background(move || c.get().fill)
                    .text_size(11.0)
                    .aria_hidden(true)
                    .text_color(move || c.get().fg_muted)
                    .child(dynamic_view(
                        move || state().1,
                        move |verdict| match verdict {
                            Some(true) => icon(Icon::Check)
                                .size(12.0)
                                .named("study-tools-right")
                                .text_color(move || c.get().status.green.fg)
                                .into_element(),
                            Some(false) => icon(Icon::X)
                                .size(12.0)
                                .named("study-tools-wrong")
                                .text_color(move || c.get().status.red.fg)
                                .into_element(),
                            None => text_bound(move || {
                                let letter = u8::try_from(opt.index())
                                    .ok()
                                    .and_then(|n| b'A'.checked_add(n))
                                    .map_or('?', char::from);
                                letter.to_string()
                            })
                            .into_element(),
                        },
                    )),
            )
            .child(
                text_bound(move || opt.with_item(|(_, o)| o.clone()))
                    .aria_hidden(true)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg),
            )
    };
    let move_pick = move |forward: bool| {
        if locked.get_untracked().is_some() {
            return;
        }
        let len = question.with_untracked(|q| q.as_ref().map_or(0, |q| q.options.len()));
        if len == 0 {
            return;
        }
        // Nothing picked: the group's tab stop is the first option, so arrows move on from it (as a radio group
        // does), not onto it.
        let from = picked.get_untracked().unwrap_or(0);
        let to = if forward {
            from.saturating_add(1).checked_rem(len).unwrap_or(0)
        } else {
            from.checked_sub(1).unwrap_or(len.saturating_sub(1))
        };
        pick(to);
        if let Some(h) = options_focus.peek(&to) {
            h.focus();
        }
    };
    col(14.0)
        .named("study-tools-quiz")
        .padding(20.0)
        .child(show(
            move || finished.get(),
            move || {
                col(12.0)
                    .named("study-tools-score")
                    .align_items(Align::Center)
                    .padding(24.0)
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                fill(
                                    &p.labels.score,
                                    &[("{right}", score.get().to_string()), ("{n}", p.quiz.len().to_string())],
                                )
                            })
                        })
                        .text_size(14.0)
                        .text_color(move || c.get().fg),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("study-tools-retake")
                            .child(text_bound(move || data.with(|p| p.labels.retake.clone())))
                            .on_click(move |_| quiz.set(Quiz::default())),
                    )
            },
        ))
        .child(show(
            move || !finished.get() && data.with(|p| p.quiz.is_empty()),
            move || {
                text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("study-tools-none")
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || !finished.get() && question.with(Option::is_some),
            move || {
                let on_cite = on_cite.clone();
                col(14.0)
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                fill(
                                    &p.labels.question_of,
                                    &[
                                        ("{i}", at.get().unwrap_or_default().saturating_add(1).to_string()),
                                        ("{n}", p.quiz.len().to_string()),
                                    ],
                                )
                            })
                        })
                        .named("study-tools-question-of")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || {
                            question
                                .with(|q| q.as_ref().map(|q| q.question.clone()))
                                .unwrap_or_default()
                        })
                        .named("study-tools-question")
                        .role(Role::Heading)
                        .text_size(16.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                    )
                    .child(
                        col(8.0)
                            .named("study-tools-options")
                            .role(Role::RadioGroup)
                            .aria_label(move || question.with(|q| q.as_ref().map(|q| q.question.clone())))
                            .on_key_down(move |ev: &KeyEvent| match &ev.key {
                                Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => {
                                    move_pick(true);
                                    true
                                }
                                Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => {
                                    move_pick(false);
                                    true
                                }
                                _ => false,
                            })
                            .child(each(
                                move || {
                                    question.with(|q| {
                                        q.as_ref()
                                            .map(|q| q.options.iter().cloned().enumerate().collect())
                                            .unwrap_or_default()
                                    })
                                },
                                |(i, _)| *i,
                                option_row,
                            )),
                    )
                    .child(
                        col(6.0)
                            .named("study-tools-verdict")
                            .role(Role::Status)
                            .aria_live(Live::Polite)
                            .child(show(
                                move || locked.get().is_some(),
                                move || {
                                    let on_cite = on_cite.clone();
                                    col(6.0)
                                        .child(
                                            text_bound(move || {
                                                let right =
                                                    question.with(|q| q.as_ref().map(|q| q.answer)) == locked.get();
                                                let verdict = data.with(|p| {
                                                    if right {
                                                        p.labels.correct.clone()
                                                    } else {
                                                        p.labels.incorrect.clone()
                                                    }
                                                });
                                                let why = question
                                                    .with(|q| q.as_ref().map(|q| q.explanation.clone()))
                                                    .unwrap_or_default();
                                                format!("{verdict} {why}")
                                            })
                                            .named("study-tools-explanation")
                                            .text_size(13.0)
                                            .text_color(move || c.get().fg),
                                        )
                                        .child(dynamic_view(
                                            move || {
                                                let id = question.with(|q| q.as_ref().and_then(|q| q.source.clone()));
                                                id.filter(|id| data.with(|p| source_number(&p.sources, id)).is_some())
                                            },
                                            move |cited| match cited {
                                                Some(id) => row(6.0)
                                                    .named("study-tools-cited")
                                                    .child(
                                                        text_bound(move || data.with(|p| p.labels.source.clone()))
                                                            .text_size(12.0)
                                                            .text_color(move || c.get().fg_muted),
                                                    )
                                                    .child(cite_button(kit, id.clone(), on_cite.clone()))
                                                    .into_element(),
                                                None => div().into_element(),
                                            },
                                        ))
                                },
                            )),
                    )
                    .child(row(8.0).justify_content(Justify::End).child(dynamic_view(
                        move || locked.get().is_some(),
                        move |is_locked: &bool| {
                            if *is_locked {
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .named("study-tools-next")
                                    .child(text_bound(move || data.with(|p| p.labels.next.clone())))
                                    .on_click(move |_| next())
                                    .into_element()
                            } else {
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("study-tools-check")
                                    .disabled(move || picked.with(Option::is_none))
                                    .child(text_bound(move || data.with(|p| p.labels.check.clone())))
                                    .on_click(move |_| check())
                                    .into_element()
                            }
                        },
                    )))
            },
        ))
}

fn guide(kit: Kit, on_cite: Option<Callback<String>>) -> Div {
    let Kit { data, c } = kit;
    let point_row = move |point: gui::component::Row<(usize, GuidePoint), usize>, on_cite: Option<Callback<String>>| {
        row(6.0)
            .named("study-tools-point")
            .align_items(Align::Start)
            .child(text("•").aria_hidden(true).text_color(move || c.get().fg_muted))
            .child(
                text_bound(move || point.with_item(|(_, p)| p.text.clone()))
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted),
            )
            .child(each(
                move || {
                    let ids = point.with_item(|(_, p)| p.sources.clone());
                    data.with(|p| {
                        ids.into_iter()
                            .filter(|id| source_number(&p.sources, id).is_some())
                            .collect::<Vec<_>>()
                    })
                },
                Clone::clone,
                move |cite| cite_button(kit, cite.key(), on_cite.clone()),
            ))
    };
    col(0.0)
        .named("study-tools-guide")
        .child(col(18.0).padding(20.0).child(each(
            move || data.with(|p| p.guide.clone()),
            |s| s.id.clone(),
            move |section| {
                let on_cite = on_cite.clone();
                col(8.0)
                    .named("study-tools-section")
                    .child(
                        row(12.0)
                            .child(
                                text_bound(move || section.index().saturating_add(1).to_string())
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || section.with_item(|s| s.title.clone()))
                                    .role(Role::Heading)
                                    .text_size(14.0)
                                    .font_weight(600)
                                    .text_color(move || c.get().fg),
                            ),
                    )
                    .child(col(6.0).padding_left(24.0).child(each(
                        move || section.with_item(|s| s.points.iter().cloned().enumerate().collect()),
                        |(i, _)| *i,
                        move |point| point_row(point, on_cite.clone()),
                    )))
            },
        )))
        .child(
            col(4.0)
                .named("study-tools-sources")
                .padding(16.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(each(
                    move || data.with(|p| p.sources.clone()),
                    |s| s.id.clone(),
                    move |s| {
                        row(12.0)
                            .child(
                                text_bound(move || s.index().saturating_add(1).to_string())
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || s.with_item(|s| s.title.clone()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                    },
                )),
        )
}
