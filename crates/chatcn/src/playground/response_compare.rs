//! Response compare: two to four model answers to one prompt side by side, like an arena. Each column streams with
//! its own caret and live stats (`generation_stats`, fixed widths, so nothing shifts), blind mode names them
//! Model A, Model B until the first vote, scrolling can move together, and below `stack_below` px the columns
//! become tabs.
//!
//! Votes are a winner, a tie or both bad; voting opens once every response has finished. Each column is a labelled
//! section with a focusable, labelled body (it scrolls from the keyboard); a finished answer is announced once.
//! Vote buttons are pressed toggles, the result line is polite and names the winner once revealed, and the winner
//! carries an ink letter mark and Preferred with a check, never colour alone. Synced scrolling follows the column
//! under the pointer or focus, by position ratio. Revealing names crossfades in 220 ms (it just appears under
//! reduced motion); switching tabs is instant.

use std::rc::Rc;
use std::time::Duration;

use gui::component::once::{self, UseModel};
use gui::component::{Row, dynamic_view, each, show};
use gui::prelude::*;
use gui::style::{Track, Tracks};
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, KeyEvent, Model, NamedKey, Role, ScrollHandle, Signal, Toggled, clock, div,
    icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::generation_stats::{GenerationStatField, GenerationStatsProps, generation_stats};
use super::parts::{letter, mark};
use crate::content::{MarkdownProps, markdown};
use crate::conversation::compare_responses::quiet;
use crate::conversation::parts::{announcer, call};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a response is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CompareStatus {
    /// Asked, no token yet.
    Pending,
    /// Tokens arriving.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Failed.
    Error,
}

impl CompareStatus {
    /// Whether it will change no more.
    #[must_use]
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Error)
    }
}

/// One model's answer.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct CompareResponse {
    /// Unique among the responses.
    pub id: String,
    /// The model id, shown once revealed.
    pub model: String,
    /// Its Markdown so far.
    pub text: String,
    /// Where it is.
    pub status: CompareStatus,
    /// Why it failed.
    pub error_text: Option<String>,
    /// Time to first token, ms.
    pub ttft_ms: Option<f64>,
    /// Total time, ms.
    pub duration_ms: Option<f64>,
    /// Output tokens.
    pub output_tokens: Option<u64>,
    /// Output speed.
    pub tokens_per_second: Option<f64>,
}

// Total equality (bits of the floats), so a response is a list item the engine can compare.
impl PartialEq for CompareResponse {
    fn eq(&self, o: &Self) -> bool {
        let bits = |v: Option<f64>| v.map(f64::to_bits);
        self.id == o.id
            && self.model == o.model
            && self.text == o.text
            && self.status == o.status
            && self.error_text == o.error_text
            && bits(self.ttft_ms) == bits(o.ttft_ms)
            && bits(self.duration_ms) == bits(o.duration_ms)
            && self.output_tokens == o.output_tokens
            && bits(self.tokens_per_second) == bits(o.tokens_per_second)
    }
}
impl Eq for CompareResponse {}

impl CompareResponse {
    /// The answer `id` from `model` reading `text`, finished.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(
        text: String,
        status: CompareStatus,
        error_text: Option<String>,
        ttft_ms: Option<f64>,
        duration_ms: Option<f64>,
        output_tokens: Option<u64>,
        tokens_per_second: Option<f64>,
    );

    /// Its stats, as the column's live line shows them.
    fn stats(&self) -> GenerationStatsProps {
        GenerationStatsProps::default()
            .fields(vec![
                GenerationStatField::Ttft,
                GenerationStatField::Duration,
                GenerationStatField::Speed,
                GenerationStatField::Tokens,
            ])
            .ttft_ms(self.ttft_ms)
            .duration_ms(self.duration_ms)
            .tokens_per_second(self.tokens_per_second)
            .output_tokens(self.output_tokens)
            .live(matches!(self.status, CompareStatus::Pending | CompareStatus::Streaming))
    }
}

/// A vote.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResponseCompareVote {
    /// This response, by id, is better.
    Winner(String),
    /// About the same.
    Tie,
    /// All of them are bad.
    Bad,
}

/// Draws a response's body instead of Markdown.
pub type CompareBody = Rc<dyn Fn(Row<CompareResponse, String>) -> Element>;

/// A comparison being built.
#[must_use = "a comparison does nothing until it is placed"]
pub struct ResponseCompare {
    responses: Value<Vec<CompareResponse>>,
    prompt: Value<String>,
    blind: Value<bool>,
    revealed: Value<bool>,
    vote: Bind<Option<ResponseCompareVote>>,
    voting: Value<bool>,
    sync: Bind<bool>,
    body_height: f32,
    stack_below: f32,
    body: Option<CompareBody>,
    on_retry: Option<Callback<String>>,
}

/// The answers `responses` (two to four) to one prompt, compared.
pub fn response_compare<M>(responses: impl IntoValue<Vec<CompareResponse>, M>) -> ResponseCompare {
    ResponseCompare {
        responses: responses.into_value(),
        prompt: Value::Fixed(String::new()),
        blind: Value::Fixed(false),
        revealed: Value::Fixed(false),
        vote: Bind::default_value(None),
        voting: Value::Fixed(true),
        sync: Bind::default_value(true),
        body_height: 360.0,
        stack_below: 640.0,
        body: None,
        on_retry: None,
    }
}

impl ResponseCompare {
    /// The prompt, above the columns, clamped to two lines.
    pub fn prompt<M>(mut self, prompt: impl IntoValue<String, M>) -> Self {
        self.prompt = prompt.into_value();
        self
    }

    /// Hide model names until the first vote.
    pub fn blind<M>(mut self, blind: impl IntoValue<bool, M>) -> Self {
        self.blind = blind.into_value();
        self
    }

    /// Reveal the names yourself.
    pub fn revealed<M>(mut self, revealed: impl IntoValue<bool, M>) -> Self {
        self.revealed = revealed.into_value();
        self
    }

    /// The vote is the caller's, both ways.
    pub fn vote(mut self, vote: impl Into<Model<Option<ResponseCompareVote>>>) -> Self {
        self.vote = self.vote.with_model(vote);
        self
    }

    /// The vote at the start, kept by the comparison.
    pub fn default_vote(mut self, vote: Option<ResponseCompareVote>) -> Self {
        self.vote = self.vote.with_default(vote);
        self
    }

    /// Hears each vote.
    pub fn on_vote(mut self, f: impl Fn(ResponseCompareVote) + 'static) -> Self {
        self.vote = self.vote.on_change(move |v: Option<ResponseCompareVote>| {
            if let Some(v) = v {
                f(v);
            }
        });
        self
    }

    /// Show the vote bar (on by default).
    pub fn voting<M>(mut self, voting: impl IntoValue<bool, M>) -> Self {
        self.voting = voting.into_value();
        self
    }

    /// Whether the columns scroll together is the caller's, both ways.
    pub fn sync_scroll(mut self, sync: impl Into<Model<bool>>) -> Self {
        self.sync = self.sync.with_model(sync);
        self
    }

    /// Whether the columns scroll together at the start (on by default).
    pub fn default_sync_scroll(mut self, sync: bool) -> Self {
        self.sync = self.sync.with_default(sync);
        self
    }

    /// Hears sync scroll turned on or off.
    pub fn on_sync_scroll_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.sync = self.sync.on_change(f);
        self
    }

    /// Each body's height, px (360 by default).
    pub fn body_height(mut self, px: f32) -> Self {
        self.body_height = px;
        self
    }

    /// Narrower than this many px, the columns become tabs (640 by default).
    pub fn stack_below(mut self, px: f32) -> Self {
        self.stack_below = px;
        self
    }

    /// Draws a body instead of Markdown.
    pub fn render_body<E: IntoElement>(mut self, f: impl Fn(Row<CompareResponse, String>) -> E + 'static) -> Self {
        self.body = Some(Rc::new(move |r| f(r).into_element()));
        self
    }

    /// Shows Retry response on a failed column; called with its id.
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
}

/// The default body: Markdown with its caret while the column streams.
fn markdown_body(row: Row<CompareResponse, String>) -> Element {
    markdown(
        MarkdownProps::default()
            .text(move || row.with_item(|r| r.text.clone()))
            .streaming(move || row.with_item(|r| r.status == CompareStatus::Streaming))
            .announce(false),
    )
}

/// What the instance shares with its columns.
#[derive(Clone, Copy)]
struct Shared {
    c: ChatcnHandle,
    vote: UseModel<Option<ResponseCompareVote>>,
    sync: UseModel<bool>,
    /// The column that leads synced scrolling: under the pointer or focus.
    lead: Signal<Option<String>>,
    /// Every column's scroller, by id.
    scrollers: Signal<Vec<(String, ScrollHandle)>>,
    /// The column shown in the stacked tabs, by id.
    tab: Signal<Option<String>>,
    width: Signal<f32>,
    stack_below: f32,
    body_height: f32,
}

impl Shared {
    fn stacked(self) -> bool {
        self.width.get() < self.stack_below
    }
}

impl IntoElement for ResponseCompare {
    fn into_element(self) -> Element {
        let Self {
            responses,
            prompt,
            blind,
            revealed,
            vote,
            voting,
            sync,
            body_height,
            stack_below,
            body,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let sh = Shared {
                c,
                vote: once::use_model(vote.clone()),
                sync: once::use_model(sync.clone()),
                lead: Signal::new(None),
                scrollers: Signal::new(Vec::new()),
                tab: Signal::new(None),
                width: Signal::new(f32::MAX),
                stack_below,
                body_height,
            };
            let all = {
                let r = responses.clone();
                move || crate::read(&r)
            };
            let all = Rc::new(all);
            let finished = {
                let all = all.clone();
                move || all().iter().all(|r| r.status.is_finished())
            };
            let finished = Rc::new(finished);
            let voted = move || sh.vote.get().flatten();
            let (b, rv) = (blind.clone(), revealed.clone());
            let named = Rc::new(move || !crate::read(&b) || crate::read(&rv) || voted().is_some());
            // The tab shown: the chosen id while it is there, else the first.
            let shown_tab = {
                let all = all.clone();
                move || {
                    let a = all();
                    sh.tab
                        .get()
                        .filter(|id| a.iter().any(|r| &r.id == id))
                        .or_else(|| a.first().map(|r| r.id.clone()))
                }
            };
            let shown_tab = Rc::new(shown_tab);
            let count = {
                let all = all.clone();
                move || all().len().clamp(1, 4)
            };
            let body = body.clone().unwrap_or_else(|| Rc::new(markdown_body));
            let col = {
                let (named, shown_tab) = (named.clone(), shown_tab.clone());
                let retry = on_retry.clone();
                let rs = responses.clone();
                move |row: Row<CompareResponse, String>| {
                    column(
                        sh,
                        row,
                        named.clone(),
                        shown_tab.clone(),
                        body.clone(),
                        rs.clone(),
                        retry.clone(),
                    )
                }
            };
            let tabs = {
                let (all, shown_tab, named) = (all.clone(), shown_tab, named.clone());
                move || tab_strip(sh, all.clone(), shown_tab.clone(), named.clone())
            };
            let p = prompt.clone();
            let has_prompt = move || !crate::read(&p).is_empty();
            let p = prompt.clone();
            let (b, b2) = (blind.clone(), blind.clone());
            let header_named = named.clone();
            let header = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(show(has_prompt, move || {
                    let p = p.clone();
                    div()
                        .named("response-compare-prompt")
                        .text_size(14.0)
                        .line_clamp(2)
                        .child(
                            text_bound(move || format!("Prompt: {}", crate::read(&p))).text_color(move || c.get().fg),
                        )
                }))
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(12.0)
                        .child(
                            div()
                                .named("response-compare-blind")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .icon_size(14.0)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(show(move || crate::read(&b), || icon(Icon::EyeOff).aria_hidden(true)))
                                .child(text_bound(move || {
                                    if !crate::read(&b2) {
                                        String::new()
                                    } else if header_named() {
                                        "Blind test: names revealed".to_owned()
                                    } else {
                                        "Blind test: model names are hidden".to_owned()
                                    }
                                })),
                        )
                        .child(sync_toggle(sh)),
                );
            let grid = div()
                .named("response-compare-columns")
                .display(Display::Grid)
                .grid_columns(move || {
                    if sh.stacked() {
                        Tracks::repeat(1, Track::Fr(1.0))
                    } else {
                        Tracks::repeat(count(), Track::Fr(1.0))
                    }
                })
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .child(each(
                    {
                        let all = all.clone();
                        move || all().into_iter().take(4).collect::<Vec<_>>()
                    },
                    |r: &CompareResponse| r.id.clone(),
                    col,
                ));
            let v = voting.clone();
            let bar = { move || vote_bar(sh, all.clone(), finished.clone(), named.clone()) };
            div()
                .named("response-compare")
                .role(Role::Region)
                .aria_label("Response compare")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .width(pct(100.0))
                .min_width(0.0)
                .on_measured(move |b| {
                    if (sh.width.get_untracked() - b.width).abs() > 0.5 {
                        sh.width.set(b.width);
                    }
                })
                .child(header)
                .child(
                    div()
                        .display(move || if sh.stacked() { Display::Block } else { Display::None })
                        .child(tabs()),
                )
                .child(grid)
                .child(show(move || crate::read(&v), bar))
        })
        .into_element()
    }
}

/// The Sync scroll switch: a pressed toggle.
fn sync_toggle(sh: Shared) -> Div {
    let c = sh.c;
    let on = move || sh.sync.get().unwrap_or(true);
    quiet(c, "response-compare-sync", Some(Icon::ArrowUpDown), || {
        "Sync scroll".to_owned()
    })
    .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
    .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
    .on_click(move |_| sh.sync.set(!sh.sync.get_untracked().unwrap_or(true)))
}

/// The name a column shows: its model once named, else Model A.
fn name_of(r: &CompareResponse, k: usize, named: bool) -> String {
    if named {
        r.model.clone()
    } else {
        format!("Model {}", letter(k))
    }
}

/// The stacked tabs.
fn tab_strip(
    sh: Shared,
    all: Rc<dyn Fn() -> Vec<CompareResponse>>,
    shown_tab: Rc<dyn Fn() -> Option<String>>,
    named: Rc<dyn Fn() -> bool>,
) -> Div {
    let c = sh.c;
    let (a2, st) = (all.clone(), shown_tab.clone());
    let step = move |by: isize| {
        let a = gui::untrack(|| a2());
        let cur = gui::untrack(|| st())
            .and_then(|id| a.iter().position(|r| r.id == id))
            .unwrap_or(0);
        let n = isize::try_from(a.len()).unwrap_or(1).max(1);
        let next = isize::try_from(cur).unwrap_or(0).saturating_add(by).rem_euclid(n);
        if let Some(r) = usize::try_from(next).ok().and_then(|k| a.get(k)) {
            sh.tab.set(Some(r.id.clone()));
        }
    };
    div()
        .named("response-compare-tabs")
        .role(Role::TabList)
        .display(Display::Flex)
        .gap(4.0)
        .padding(4.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
        .on_key_down(move |ev: &KeyEvent| match ev.key {
            gui::Key::Named(NamedKey::ArrowRight) => {
                step(1);
                true
            }
            gui::Key::Named(NamedKey::ArrowLeft) => {
                step(-1);
                true
            }
            _ => false,
        })
        .child(each(
            move || all(),
            |r: &CompareResponse| r.id.clone(),
            move |row: Row<CompareResponse, String>| {
                let id = row.key();
                let i = Interaction::new();
                let named = named.clone();
                let shown_tab = shown_tab.clone();
                let mine = id.clone();
                let on = Rc::new(move || shown_tab().as_deref() == Some(mine.as_str()));
                let (on1, on2, on3) = (on.clone(), on.clone(), on);
                div()
                    .named("response-compare-tab")
                    .interaction(i)
                    .role(Role::Tab)
                    .focusable()
                    .aria_selected(move || Some(on1()))
                    .text_color(move || if on2() { c.get().fg } else { c.get().fg_muted })
                    .background(move || on3().then(|| c.get().card))
                    .flex_grow(1.0)
                    .height(32.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .gap(6.0)
                    .radius(move || c.get().radius.md)
                    .text_size(13.0)
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| sh.tab.set(Some(id.clone())))
                    .child(text_bound(move || name_of(&row.item(), row.index(), named())))
            },
        ))
}

/// One column.
fn column(
    sh: Shared,
    row: Row<CompareResponse, String>,
    named: Rc<dyn Fn() -> bool>,
    shown_tab: Rc<dyn Fn() -> Option<String>>,
    body: CompareBody,
    responses: Value<Vec<CompareResponse>>,
    retry: Option<Callback<String>>,
) -> Div {
    let c = sh.c;
    let id = row.key();
    let scroll = ScrollHandle::new();
    // Registered once mounted (a render writes no live state), removed when the column goes.
    let joined = id.clone();
    gui::component::on_mounted(move || {
        if sh.scrollers.is_alive() {
            sh.scrollers.update(|v| v.push((joined, scroll)));
        }
    });
    let gone = id.clone();
    gui::on_cleanup(move || {
        if sh.scrollers.is_alive() {
            sh.scrollers.update(|v| v.retain(|(x, _)| *x != gone));
        }
    });
    // Synced scrolling: the leading column hands its position ratio to the others after each layout.
    let last = Signal::new(-1.0_f32);
    let me = id.clone();
    scroll.on_layout(move |l| {
        let leads = sh.lead.with_untracked(|x| x.as_deref() == Some(me.as_str()));
        if !leads || !sh.sync.get_untracked().unwrap_or(true) || l.max.1 <= 0.0 {
            return false;
        }
        let ratio = (l.offset.1 / l.max.1).clamp(0.0, 1.0);
        if (ratio - last.get_untracked()).abs() < 1e-4 {
            return false;
        }
        last.set(ratio);
        let mut moved = false;
        sh.scrollers.with_untracked(|v| {
            for (other, h) in v {
                if *other != me
                    && let Some(ol) = h.layout()
                {
                    h.scroll_to((0.0, ratio * ol.max.1));
                    moved = true;
                }
            }
        });
        moved
    });
    let lead_id = id.clone();
    let lead = move || sh.lead.set(Some(lead_id.clone()));
    let lead2 = lead.clone();
    let k = move || row.index();
    let tab_id = id.clone();
    let streaming = move || row.with_item(|r| r.status == CompareStatus::Streaming);
    let pending = move || row.with_item(|r| r.status == CompareStatus::Pending);
    let failed = move || row.with_item(|r| r.status == CompareStatus::Error);
    let won = { move || sh.vote.get().flatten() == Some(ResponseCompareVote::Winner(id.clone())) };
    let won = Rc::new(won);
    let region = Interaction::new();
    let (n1, n2, n3) = (named.clone(), named.clone(), named.clone());
    let (w1, w2) = (won.clone(), won);
    let name = dynamic_view(
        move || n1(),
        move |on: &bool| {
            let n2 = n2.clone();
            let anim = (*on && !motion::reduced()).then(|| motion::fade_in(0.22));
            let t = text_bound(move || name_of(&row.item(), row.index(), n2()))
                .named("response-compare-name")
                .text_size(13.0)
                .font_weight(500)
                .truncate(true)
                .font_family(move || c.mono());
            match anim {
                Some(a) => div().min_width(0.0).animation(a).child(t),
                None => div().min_width(0.0).child(t),
            }
        },
    );
    let retry_view = move || {
        let retry = retry.clone();
        let responses = responses.clone();
        let rid = row.key();
        div()
            .named("response-compare-error")
            .role(Role::Alert)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Start)
            .gap(10.0)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(6.0)
                    .text_size(13.0)
                    .icon_size(14.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(icon(Icon::CircleAlert).aria_hidden(true).margin_top(2.0))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(gui::text("Failed").font_weight(500))
                            .child(text_bound(move || {
                                row.with_item(|r| r.error_text.clone())
                                    .unwrap_or_else(|| "This response stopped before it finished.".to_owned())
                            })),
                    ),
            )
            .when_some(retry, move |d, f| {
                d.child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("response-compare-retry")
                        .icon_start(icon(Icon::RotateCcw))
                        .child("Retry response")
                        .on_click(move |_| {
                            // Only a column still failed in the data asks again.
                            let still = crate::read(&responses)
                                .iter()
                                .any(|r| r.id == rid && r.status == CompareStatus::Error);
                            if still {
                                call(Some(&f), rid.clone());
                            }
                        }),
                )
            })
    };
    let a_label = move || format!("Response {}", letter(row.index()));
    div()
        .named("response-compare-column")
        .role(Role::Region)
        .aria_label(move || Some(name_of(&row.item(), row.index(), named())))
        .display(move || {
            if sh.stacked() && shown_tab().as_deref() != Some(tab_id.as_str()) {
                Display::None
            } else {
                Display::Flex
            }
        })
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .border_left(move || if k() > 0 && !sh.stacked() { 1.0 } else { 0.0 })
        .border_color(move || c.get().border)
        .on_hover(move |inside| {
            if inside {
                lead();
            }
        })
        .child(
            div()
                .named("response-compare-head")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(44.0)
                .padding_x(16.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(mark(c, move || letter(row.index()), move || w1()))
                .child(name)
                .child(div().flex_grow(1.0))
                .child(show(
                    move || w2(),
                    move || {
                        div()
                            .named("response-compare-preferred")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .icon_size(12.0)
                            .text_size(12.0)
                            .font_weight(500)
                            .child(icon(Icon::Check).aria_hidden(true))
                            .child(gui::text("Preferred"))
                    },
                ))
                .child(show(streaming, || {
                    shadcn::spinner().size(12.0).named("response-compare-spinner")
                })),
        )
        .child(
            div()
                .named("response-compare-body")
                .interaction(region)
                .role(Role::Region)
                .focusable()
                .aria_label(move || Some(a_label()))
                .track_scroll(&scroll)
                .height(sh.body_height)
                .overflow_y(Overflow::Scroll)
                .padding(16.0)
                .text_size(14.0)
                .ring(move || region.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_key_down(move |_| {
                    lead2();
                    false
                })
                .child(show(
                    pending,
                    move || {
                        // Thinking shows only after 300 ms of waiting, counted from each time this column (a
                        // row keyed by its id) turns pending: the timer lives in this branch, so it starts on entry
                        // and ends on leaving.
                        let late = Signal::new(false);
                        let _t = clock::after(Duration::from_millis(300), move || {
                            if late.is_alive() {
                                late.set(true);
                            }
                        });
                        show(
                            move || late.get(),
                            move || {
                                div()
                                    .named("response-compare-thinking")
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(4.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(gui::text("Thinking").shimmer(motion::shimmer()))
                                    .child(
                                        gui::text("Waiting for the first token")
                                            .text_size(12.0)
                                            .text_color(move || c.get().fg_subtle),
                                    )
                            },
                        )
                    },
                ))
                .child(show(move || !pending() && !failed(), move || body(row)))
                .child(show(failed, retry_view)),
        )
        .child(
            div()
                .padding_x(16.0)
                .padding_y(10.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(generation_stats(move || row.with_item(CompareResponse::stats))),
        )
        .child(announcer("response-compare-done", move || {
            if row.with_item(|r| r.status == CompareStatus::Done) {
                format!("{} finished", name_of(&row.item(), row.index(), n3()))
            } else {
                String::new()
            }
        }))
}

/// The vote bar and its result line.
fn vote_bar(
    sh: Shared,
    all: Rc<dyn Fn() -> Vec<CompareResponse>>,
    finished: Rc<dyn Fn() -> bool>,
    named: Rc<dyn Fn() -> bool>,
) -> Div {
    let c = sh.c;
    let cast = move |v: ResponseCompareVote| sh.vote.set(Some(v));
    let pressed = move |v: &ResponseCompareVote| {
        Some(if sh.vote.get().flatten().as_ref() == Some(v) {
            Toggled::True
        } else {
            Toggled::False
        })
    };
    let open = finished.clone();
    let vote_button = Rc::new(
        move |name: &'static str, label: Rc<dyn Fn() -> String>, v: Rc<dyn Fn() -> Option<ResponseCompareVote>>| {
            let (open, open2) = (open.clone(), open.clone());
            let v2 = v.clone();
            let named = label.clone();
            quiet(c, name, None, move || label())
                .aria_label(move || Some(named()))
                .border(1.0)
                .border_color(move || c.get().border)
                .unavailable(move || !open())
                .opacity(move || if open2() { 1.0 } else { 0.5 })
                .aria_pressed(move || v().and_then(|v| pressed(&v)))
                .on_click(move |_| {
                    if let Some(v) = v2() {
                        cast(v);
                    }
                })
        },
    );
    let a2 = all.clone();
    let vb = vote_button.clone();
    let winners = each(
        move || a2().into_iter().take(4).collect::<Vec<_>>(),
        |r: &CompareResponse| r.id.clone(),
        move |row: Row<CompareResponse, String>| {
            let id = row.key();
            vb(
                "response-compare-vote",
                Rc::new(move || format!("{} is better", letter(row.index()))),
                Rc::new(move || Some(ResponseCompareVote::Winner(id.clone()))),
            )
        },
    );
    let (f2, n2, a3) = (finished.clone(), named.clone(), all.clone());
    let result = move || match sh.vote.get().flatten() {
        Some(ResponseCompareVote::Winner(id)) => {
            let a = a3();
            match a.iter().position(|r| r.id == id) {
                Some(k) => a
                    .get(k)
                    .map_or_else(String::new, |r| format!("You preferred {}", name_of(r, k, true))),
                None => String::new(),
            }
        }
        Some(ResponseCompareVote::Tie) => "You called it a tie".to_owned(),
        Some(ResponseCompareVote::Bad) => "You marked every response as bad".to_owned(),
        None if !f2() => "Voting opens when every response finishes".to_owned(),
        None if !n2() => "Names are revealed after you vote".to_owned(),
        None => "Which response is better?".to_owned(),
    };
    div()
        .named("response-compare-vote-bar")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(8.0)
        .child(
            div()
                .named("response-compare-result")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .child(text_bound(result)),
        )
        .child(
            div()
                .role(Role::Group)
                .aria_label("Vote")
                .display(Display::Flex)
                .flex_wrap(true)
                .justify_content(Justify::Center)
                .gap(8.0)
                .child(winners)
                .child(vote_button(
                    "response-compare-tie",
                    Rc::new(|| "Tie".to_owned()),
                    Rc::new(|| Some(ResponseCompareVote::Tie)),
                ))
                .child(vote_button(
                    "response-compare-bad",
                    Rc::new(move || if all().len() > 2 { "All are bad" } else { "Both are bad" }.to_owned()),
                    Rc::new(|| Some(ResponseCompareVote::Bad)),
                )),
        )
}
