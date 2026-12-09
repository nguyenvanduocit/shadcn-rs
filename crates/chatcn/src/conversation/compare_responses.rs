//! Compare responses: two candidate answers written side by side under one question; the reader prefers one (the
//! button under it, or 1 and 2), calls them about the same, or skips. The choice waits until neither is still
//! writing. Once chosen, the kept answer settles into the thread as an ordinary reply, with a quiet line saying what
//! was chosen and the other answer one press away.
//!
//! Each column scrolls on its own inside `max_height` and is a focusable region named Response 1 or 2. Narrower than
//! `stack_below` the two stack behind a two-way toggle of pressed buttons. A failed answer says why in red with
//! Retry response when `on_retry` is given. The status line under the question is polite; the settle is announced
//! once ("Response 2 kept in the thread").
//!
//! Motion: the settle slides the kept answer from its column in 280 ms (transform only) and the record fades in
//! after; chosen by key, nothing slides. Under reduced motion only the fades.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::show;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::{Track, Tracks};
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, Element, Icon, KeyEvent, Live, Model, Role, Signal, SvgIcon, Toggled,
    div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use crate::content::{MarkdownProps, markdown};
use crate::conversation::parts::{announcer, call};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

static SCALE: SvgIcon = SvgIcon::new(
    "lucide/scale",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m16 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/><path d="m2 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/><path d="M7 21h10"/><path d="M12 3v18"/><path d="M3 7h2c2 0 5-1 7-2 2 1 5 2 7 2h2"/></svg>"#,
);
static SKIP: SvgIcon = SvgIcon::new(
    "lucide/skip-forward",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 4 15 12 5 20 5 4"/><line x1="19" x2="19" y1="5" y2="19"/></svg>"#,
);

/// How long the kept answer slides, seconds.
const SETTLE: f32 = 0.28;

/// Where a candidate is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CandidateStatus {
    /// Still being written.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Stopped with an error.
    Error,
}

/// One of the two answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Candidate {
    /// Its id.
    pub id: String,
    /// Its Markdown so far.
    pub text: String,
    /// Where it is.
    pub status: CandidateStatus,
    /// Why it stopped, for an error.
    pub error: Option<String>,
}

impl Candidate {
    /// The answer `id` reading `text`, finished.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(status: CandidateStatus, error: Option<String>);
}

/// What the reader chose.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    /// This answer, by id.
    Pick(String),
    /// About the same.
    Tie,
    /// No opinion.
    Skip,
}

/// Where 1 and 2 are heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CompareHotkeys {
    /// While focus is inside the comparison.
    #[default]
    Focus,
    /// Anywhere a text field does not take them (the newest comparison in a thread).
    Global,
    /// Not at all.
    Off,
}

/// Every string it says; `{n}` stands for 1 or 2.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompareResponsesLabels {
    /// "Which response do you prefer?"
    pub question: String,
    /// "Response {n}".
    pub response: String,
    /// "I prefer this one".
    pub prefer: String,
    /// "About the same".
    pub tie: String,
    /// "Skip".
    pub skip: String,
    /// "Both answers are still writing".
    pub both_writing: String,
    /// "Response {n} is still writing".
    pub one_writing: String,
    /// "Response {n} did not finish".
    pub one_failed: String,
    /// "Pick one, or press 1 or 2".
    pub ready: String,
    /// "Thinking".
    pub thinking: String,
    /// "This response stopped before it finished."
    pub failed: String,
    /// "Retry response".
    pub retry: String,
    /// "Response {n} kept in the thread".
    pub kept: String,
    /// "You preferred response {n}".
    pub preferred: String,
    /// "You rated both the same".
    pub tied: String,
    /// "You skipped the comparison".
    pub skipped: String,
    /// "Show response {n}".
    pub show_other: String,
    /// "Hide response {n}".
    pub hide_other: String,
}

impl Default for CompareResponsesLabels {
    fn default() -> Self {
        Self {
            question: "Which response do you prefer?".to_owned(),
            response: "Response {n}".to_owned(),
            prefer: "I prefer this one".to_owned(),
            tie: "About the same".to_owned(),
            skip: "Skip".to_owned(),
            both_writing: "Both answers are still writing".to_owned(),
            one_writing: "Response {n} is still writing".to_owned(),
            one_failed: "Response {n} did not finish".to_owned(),
            ready: "Pick one, or press 1 or 2".to_owned(),
            thinking: "Thinking".to_owned(),
            failed: "This response stopped before it finished.".to_owned(),
            retry: "Retry response".to_owned(),
            kept: "Response {n} kept in the thread".to_owned(),
            preferred: "You preferred response {n}".to_owned(),
            tied: "You rated both the same".to_owned(),
            skipped: "You skipped the comparison".to_owned(),
            show_other: "Show response {n}".to_owned(),
            hide_other: "Hide response {n}".to_owned(),
        }
    }
}

impl CompareResponsesLabels {
    setters!(
        question: String,
        response: String,
        prefer: String,
        tie: String,
        skip: String,
        both_writing: String,
        one_writing: String,
        one_failed: String,
        ready: String,
        thinking: String,
        failed: String,
        retry: String,
        kept: String,
        preferred: String,
        tied: String,
        skipped: String,
        show_other: String,
        hide_other: String,
    );
}

/// `words` with `{n}` as `k + 1`.
fn nth(words: &str, k: usize) -> String {
    words.replace("{n}", &k.saturating_add(1).to_string())
}

/// Draws a candidate's body.
pub type CandidateBody = Rc<dyn Fn(Computed<Candidate>) -> Element>;

/// A comparison being built.
#[must_use = "a comparison does nothing until it is placed"]
pub struct CompareResponses {
    responses: Value<[Candidate; 2]>,
    choice: Bind<Option<Choice>>,
    on_retry: Option<Callback<String>>,
    hotkeys: CompareHotkeys,
    stack_below: f32,
    max_height: f32,
    body: Option<CandidateBody>,
    labels: CompareResponsesLabels,
}

/// The two answers `responses`, compared.
pub fn compare_responses<M>(responses: impl IntoValue<[Candidate; 2], M>) -> CompareResponses {
    CompareResponses {
        responses: responses.into_value(),
        choice: Bind::default_value(None),
        on_retry: None,
        hotkeys: CompareHotkeys::Focus,
        stack_below: 600.0,
        max_height: 416.0,
        body: None,
        labels: CompareResponsesLabels::default(),
    }
}

impl CompareResponses {
    /// The choice is the caller's, both ways.
    pub fn choice(mut self, choice: impl Into<Model<Option<Choice>>>) -> Self {
        self.choice = self.choice.with_model(choice);
        self
    }

    /// The choice at the start, kept by the comparison.
    pub fn default_choice(mut self, choice: Option<Choice>) -> Self {
        self.choice = self.choice.with_default(choice);
        self
    }

    /// Hears the choice.
    pub fn on_choose(mut self, f: impl Fn(Choice) + 'static) -> Self {
        self.choice = self.choice.on_change(move |c: Option<Choice>| {
            if let Some(c) = c {
                f(c);
            }
        });
        self
    }

    /// Shows Retry response on a failed answer; called with its id.
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// Where 1 and 2 are heard.
    pub fn hotkeys(mut self, hotkeys: CompareHotkeys) -> Self {
        self.hotkeys = hotkeys;
        self
    }

    /// Narrower than this many px, the two stack behind a toggle (600 by default).
    pub fn stack_below(mut self, px: f32) -> Self {
        self.stack_below = px;
        self
    }

    /// A column's height cap, px (416, 26 rem, by default).
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px;
        self
    }

    /// Draws a body instead of Markdown.
    pub fn body<E: IntoElement>(mut self, f: impl Fn(Computed<Candidate>) -> E + 'static) -> Self {
        self.body = Some(Rc::new(move |c| f(c).into_element()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: CompareResponsesLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The default body: the Markdown, streaming while it is written.
fn markdown_body(c: Computed<Candidate>) -> Element {
    markdown(
        MarkdownProps::default()
            .text(move || c.with(|c| c.text.clone()))
            .streaming(move || c.with(|c| c.status == CandidateStatus::Streaming))
            .announce(false),
    )
}

/// A quiet text button under the comparison and in the record (response-compare's vote bar too).
pub(crate) fn quiet(
    c: ChatcnHandle,
    name: &'static str,
    glyph: Option<Icon>,
    label: impl Fn() -> String + 'static,
) -> Div {
    let i = Interaction::new();
    let el = div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(28.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .text_size(13.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(text_bound(label));
    match glyph {
        Some(g) => el.child(icon(g).aria_hidden(true)),
        None => el,
    }
}

impl IntoElement for CompareResponses {
    fn into_element(self) -> Element {
        let Self {
            responses,
            choice,
            on_retry,
            hotkeys,
            stack_below,
            max_height,
            body,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let choice: UseModel<Option<Choice>> = once::use_model(choice.clone());
            let r = responses.clone();
            let all = Computed::new(move || crate::read(&r));
            let cand = |k: usize| Computed::new(move || all.with(|a| a.get(k).cloned().unwrap_or_default()));
            let cands = [cand(0), cand(1)];
            let status = move |k: usize| cands.get(k).map_or(CandidateStatus::Done, |c| c.with(|c| c.status));
            let writing = Computed::new(move || (0..2).filter(|&k| status(k) == CandidateStatus::Streaming).count());
            let can_pick = move |k: usize| writing.get() == 0 && status(k) == CandidateStatus::Done;
            let can_tie = move || writing.get() == 0 && (0..2).all(|k| status(k) == CandidateStatus::Done);
            let chosen = Computed::new(move || choice.get().flatten());
            let by_key = Signal::new(false);
            let width = Signal::new(f32::MAX);
            let stacked = Computed::new(move || width.get() < stack_below);
            // The stacked view shows a response by id, so a reorder keeps the one the reader chose.
            let view_id = Signal::new(None::<String>);
            let view = Computed::new(move || {
                view_id
                    .with(|v| {
                        v.as_ref()
                            .and_then(|id| all.with(|a| a.iter().position(|c| &c.id == id)))
                    })
                    .unwrap_or(0)
            });
            let choose = Rc::new(move |pick: Choice, key: bool| {
                let ok = match &pick {
                    Choice::Pick(id) => {
                        let k = all.with_untracked(|a| a.iter().position(|c| &c.id == id));
                        k.is_some_and(|k| gui::untrack(|| can_pick(k)))
                    }
                    Choice::Tie => gui::untrack(can_tie),
                    Choice::Skip => true,
                };
                if ok && chosen.get_untracked().is_none() {
                    by_key.set(key);
                    choice.set(Some(pick));
                }
            });
            // The kept answer: the pick, else the first.
            let kept = Computed::new(move || match chosen.get() {
                Some(Choice::Pick(id)) => all.with(|a| a.iter().position(|c| c.id == id)).unwrap_or(0),
                _ => 0,
            });
            let hot = choose.clone();
            let digit = move |ev: &KeyEvent| {
                if ev.modifiers.primary() || ev.modifiers.alt {
                    return false;
                }
                let k = match &ev.key {
                    gui::Key::Character(ch) if ch == "1" => 0,
                    gui::Key::Character(ch) if ch == "2" => 1,
                    _ => return false,
                };
                if chosen.get_untracked().is_some() {
                    return false;
                }
                let id = all.with_untracked(|a| a.get(k).map(|c| c.id.clone()));
                if let Some(id) = id {
                    hot(Choice::Pick(id), true);
                }
                true
            };
            let body = body.clone().unwrap_or_else(|| Rc::new(markdown_body));
            let l = labels.clone();
            let status_line = move || match writing.get() {
                2 => l.both_writing.clone(),
                1 => {
                    let k = usize::from(status(0) != CandidateStatus::Streaming);
                    nth(&l.one_writing, k)
                }
                _ => match (0..2).find(|&k| status(k) == CandidateStatus::Error) {
                    Some(k) => nth(&l.one_failed, k),
                    None => l.ready.clone(),
                },
            };
            let column = |k: usize| {
                let cand = cands.get(k).copied().unwrap_or(cands[0]);
                let l = labels.clone();
                let streaming = move || cand.with(|c| c.status == CandidateStatus::Streaming);
                let failed = move || cand.with(|c| c.status == CandidateStatus::Error);
                let body = body.clone();
                let retry = on_retry.clone();
                let pick = choose.clone();
                let p = Interaction::new();
                let region = Interaction::new();
                let thinking = l.thinking.clone();
                div()
                    .named("compare-responses-column")
                    .display(move || {
                        if stacked.get() && view.get() != k {
                            Display::None
                        } else {
                            Display::Flex
                        }
                    })
                    .flex_direction(FlexDirection::Column)
                    .min_width(0.0)
                    .border_left(move || if k == 1 && !stacked.get() { 1.0 } else { 0.0 })
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .named("compare-responses-scroll")
                            .interaction(region)
                            .role(Role::Region)
                            .focusable()
                            .aria_label(nth(&l.response, k))
                            .aria_busy(streaming)
                            .max_height(max_height)
                            .overflow_y(Overflow::Scroll)
                            .flex_grow(1.0)
                            .padding_x(16.0)
                            .padding_top(14.0)
                            .padding_bottom(16.0)
                            .ring(move || region.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .margin_bottom(12.0)
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .child(gui::text(nth(&l.response, k)))
                                    .child(show(streaming, || {
                                        shadcn::spinner().size(12.0).named("compare-responses-spinner")
                                    }))
                                    .child(show(failed, move || {
                                        icon(Icon::CircleAlert)
                                            .size(14.0)
                                            .aria_hidden(true)
                                            .text_color(move || c.get().status.red.fg)
                                    })),
                            )
                            .child(show(
                                move || streaming() && cand.with(|c| c.text.is_empty()),
                                move || {
                                    div()
                                        .named("compare-responses-thinking")
                                        .text_size(14.0)
                                        .text_color(move || c.get().fg_muted)
                                        .child(gui::text(thinking.clone()).shimmer(motion::shimmer()))
                                },
                            ))
                            // A column holds whichever response is at its place; another response there (a
                            // reorder) is another body, so the body is keyed by the response's id. Streaming into
                            // the same response keeps it.
                            .child(gui::component::dynamic_view(move || cand.with(|c| c.id.clone()), {
                                let body = body.clone();
                                move |_: &String| body(cand)
                            }))
                            .child(show(failed, {
                                let words = l.failed.clone();
                                let retry_label = l.retry.clone();
                                move || {
                                    let retry = retry.clone();
                                    let retry_label = retry_label.clone();
                                    let words = words.clone();
                                    let words = move || cand.with(|c| c.error.clone()).unwrap_or_else(|| words.clone());
                                    div()
                                        .named("compare-responses-error")
                                        .role(Role::Alert)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .align_items(Align::Start)
                                        .gap(10.0)
                                        .margin_top(12.0)
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .align_items(Align::Center)
                                                .gap(6.0)
                                                .text_size(13.0)
                                                .text_color(move || c.get().status.red.fg)
                                                .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
                                                .child(text_bound(words)),
                                        )
                                        .when_some(retry, move |d, f| {
                                            d.child(
                                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                                    .named("compare-responses-retry")
                                                    .icon_start(icon(Icon::RotateCcw))
                                                    .child(retry_label)
                                                    .on_click(move |_| {
                                                        let id = cand.with_untracked(|c| c.id.clone());
                                                        call(Some(&f), id);
                                                    }),
                                            )
                                        })
                                }
                            })),
                    )
                    .child(
                        div()
                            .named("compare-responses-prefer")
                            .interaction(p)
                            .role(Role::Button)
                            .focusable()
                            .unavailable(move || !can_pick(k))
                            .aria_label(format!("{}, {}", l.prefer, nth(&l.response, k)))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .height(44.0)
                            .padding_x(16.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(13.0)
                            .font_weight(500)
                            .cursor(move || can_pick(k).then_some(Cursor::Pointer))
                            .text_color(move || {
                                let t = c.get();
                                if !can_pick(k) {
                                    t.fg_subtle
                                } else if p.hovered() {
                                    t.fg
                                } else {
                                    t.fg_muted
                                }
                            })
                            .background(move || (p.hovered() && can_pick(k)).then(|| c.get().fill_hover))
                            .ring(move || p.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                let id = cand.with_untracked(|c| c.id.clone());
                                pick(Choice::Pick(id), false);
                            })
                            .child(gui::text(l.prefer.clone()))
                            .child(
                                shadcn::kbd()
                                    .aria_hidden(true)
                                    .child(gui::text(k.saturating_add(1).to_string())),
                            ),
                    )
            };
            let toggle_button = |k: usize| {
                let i = Interaction::new();
                div()
                    .named("compare-responses-toggle")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(nth(&labels.response, k))
                    .aria_pressed(move || Some(if view.get() == k { Toggled::True } else { Toggled::False }))
                    .flex_grow(1.0)
                    .height(32.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.md)
                    .text_size(13.0)
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .text_color(move || if view.get() == k { c.get().fg } else { c.get().fg_muted })
                    .background(move || (view.get() == k).then(|| c.get().fill))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| view_id.set(all.with_untracked(|a| a.get(k).map(|c| c.id.clone()))))
                    .child(gui::text(nth(&labels.response, k)))
            };
            let (tie_l, skip_l) = (labels.tie.clone(), labels.skip.clone());
            let (tie_pick, skip_pick) = (choose.clone(), choose.clone());
            let comparison = div()
                .named("compare-responses-box")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(12.0)
                        .child(
                            gui::text(labels.question.clone())
                                .named("compare-responses-question")
                                .text_size(13.0)
                                .font_weight(500),
                        )
                        .child(
                            div()
                                .named("compare-responses-status")
                                .role(Role::Status)
                                .aria_live(Live::Polite)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(text_bound(status_line)),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().card)
                        .overflow(Overflow::Hidden)
                        .child(
                            div()
                                .named("compare-responses-toggles")
                                .role(Role::Group)
                                .display(move || if stacked.get() { Display::Flex } else { Display::None })
                                .gap(4.0)
                                .padding(6.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(toggle_button(0))
                                .child(toggle_button(1)),
                        )
                        .child(
                            div()
                                .display(Display::Grid)
                                .grid_columns(move || Tracks::repeat(if stacked.get() { 1 } else { 2 }, Track::Fr(1.0)))
                                .child(column(0))
                                .child(column(1)),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .gap(8.0)
                        .child(
                            quiet(c, "compare-responses-tie", Some(Icon::Svg(&SCALE)), move || {
                                tie_l.clone()
                            })
                            .unavailable(move || !can_tie())
                            .opacity(move || if can_tie() { 1.0 } else { 0.5 })
                            .on_click(move |_| tie_pick(Choice::Tie, false)),
                        )
                        .child(
                            quiet(c, "compare-responses-skip", Some(Icon::Svg(&SKIP)), move || {
                                skip_l.clone()
                            })
                            .on_click(move |_| skip_pick(Choice::Skip, false)),
                        ),
                );
            let settled_labels = labels.clone();
            let settled_body = body.clone();
            let settled = move || {
                let l = settled_labels.clone();
                let k = kept.get_untracked();
                let open = Signal::new(false);
                // From its column: the second column sits half the width to the right.
                let from = if k == 1 && !stacked.get_untracked() && width.get_untracked() < f32::MAX {
                    width.get_untracked() / 2.0
                } else {
                    0.0
                };
                let slide = !by_key.get_untracked() && !motion::reduced() && from > 0.0;
                let enter = if slide {
                    Animation::new(
                        vec![Keyframe::new(
                            0.0,
                            Pose::default().translate_x(Some(gui::Calc::px(from))),
                        )],
                        SETTLE,
                        motion::EASE_OUT,
                    )
                } else {
                    motion::fade_in(motion::FAST)
                };
                // Everything below follows the kept id: `kept` finds its position again on every change, so a
                // reorder of the responses never shows the other answer as the kept one.
                let other_k = move || 1_usize.saturating_sub(kept.get());
                let rl = l.clone();
                let record = move || match chosen.get() {
                    Some(Choice::Pick(_)) => nth(&rl.preferred, kept.get()),
                    Some(Choice::Tie) => rl.tied.clone(),
                    _ => rl.skipped.clone(),
                };
                let (show_l, hide_l) = (l.show_other.clone(), l.hide_other);
                let kept_c = Computed::new(move || {
                    let k = kept.get();
                    all.with(|a| a.get(k).cloned().unwrap_or_default())
                });
                let other_c = Computed::new(move || {
                    let k = other_k();
                    all.with(|a| a.get(k).cloned().unwrap_or_default())
                });
                let other_body = settled_body.clone();
                div()
                    .named("compare-responses-settled")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        div()
                            .named("compare-responses-kept")
                            .animation(enter)
                            .child(settled_body(kept_c)),
                    )
                    .child(
                        div()
                            .named("compare-responses-record")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .text_size(12.0)
                            .icon_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .animation(motion::fade_in(motion::FAST).delay(if slide { SETTLE } else { 0.0 }))
                            .child(icon(Icon::Svg(&SCALE)).aria_hidden(true))
                            .child(text_bound(record))
                            .child(gui::text("\u{b7}").aria_hidden(true))
                            .child(
                                quiet(
                                    c,
                                    "compare-responses-other-toggle",
                                    Some(Icon::ChevronDown),
                                    move || {
                                        let words = if open.get() { &hide_l } else { &show_l };
                                        nth(words, other_k())
                                    },
                                )
                                .height(24.0)
                                .padding_x(4.0)
                                .text_size(12.0)
                                .aria_expanded(move || Some(open.get()))
                                .on_click(move |_| open.update(|o| *o = !*o)),
                            ),
                    )
                    .child(show(
                        move || open.get(),
                        move || {
                            div()
                                .named("compare-responses-other")
                                .padding(16.0)
                                .radius(move || c.get().radius.lg)
                                .border(1.0)
                                .border_color(move || c.get().border)
                                .animation(motion::fade_in(motion::FAST))
                                .child(other_body(other_c))
                        },
                    ))
            };
            let kept_label = labels.kept.clone();
            let root = div()
                .named("compare-responses")
                .role(Role::Region)
                .aria_label(labels.question.clone())
                .width(pct(100.0))
                .min_width(0.0)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (width.get_untracked() - b.width).abs() > 0.5 {
                        width.set(b.width);
                    }
                })
                .child(show(move || chosen.get().is_none(), move || comparison.clone()))
                .child(show(move || chosen.get().is_some(), settled))
                .child(announcer("compare-responses-announce", move || {
                    if chosen.get().is_some() {
                        nth(&kept_label, kept.get())
                    } else {
                        String::new()
                    }
                }));
            match hotkeys {
                CompareHotkeys::Focus => root.on_key_down(digit),
                CompareHotkeys::Global => root.on_window_key(digit),
                CompareHotkeys::Off => root,
            }
        })
        .into_element()
    }
}
