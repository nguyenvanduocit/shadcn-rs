//! A retriever's trace: the query, its rewritten variants, the chunks the first stage found with their scores,
//! and the reranked order, with a line from each chunk's first place to its new one.
//!
//! Choosing a variant dims every chunk it did not find. Selecting a chunk shows its text with the query terms
//! marked and every score. On a narrow panel only the reranked list shows, each row with its movement. Rank changes
//! are said in words (up 5); rows are pressed buttons; the lines are decorative, both lists carry the order. Tab
//! goes variants, first stage rows, then reranked rows. When reranking lands, rows glide to their places over
//! 280 ms on the in-out curve, then the lines fade in; with reduced motion rows move at once and the fade stays.
//! A failed stage keeps what came before it.

use std::collections::HashMap;
use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Figure, Icon, Model, Role, ScrollHandle, Signal, Span, div, icon, span,
    text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::data::parts::{canvas, fl, px32, stroke};
use crate::playground::{highlight_chunk_terms, query_terms};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// How a query variant was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RetrievalVariantKind {
    /// The question as asked.
    #[default]
    Original,
    /// A rewrite.
    Rewrite,
    /// A hypothetical answer (HyDE).
    Hyde,
    /// Keywords.
    Keywords,
}

impl RetrievalVariantKind {
    fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Rewrite => "Rewrite",
            Self::Hyde => "HyDE",
            Self::Keywords => "Keywords",
        }
    }
}

/// A query variant.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetrievalVariant {
    /// Unique id.
    pub id: String,
    /// The text searched.
    pub text: String,
    /// How it was made.
    pub kind: RetrievalVariantKind,
}

impl RetrievalVariant {
    /// A variant.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>, kind: RetrievalVariantKind) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            kind,
        }
    }
}

/// A chunk the first stage found.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RetrievalCandidate {
    /// Unique id.
    pub id: String,
    /// The chunk's text.
    pub text: String,
    /// Its document.
    pub source: String,
    /// Where in it (`p. 3`).
    pub location: Option<String>,
    /// First stage rank, 1-based.
    pub rank: usize,
    /// First stage score.
    pub score: f64,
    /// Vector similarity.
    pub vector_score: Option<f64>,
    /// Keyword score.
    pub keyword_score: Option<f64>,
    /// The reranker's score, once reranking is done.
    pub rerank_score: Option<f64>,
    /// The variants that found it.
    pub variants: Vec<String>,
    /// It was used in the answer.
    pub used: bool,
    /// Its length in tokens.
    pub tokens: Option<usize>,
}

// Scores are finite numbers from the trace; equality is total for them.
impl Eq for RetrievalCandidate {}

impl RetrievalCandidate {
    /// A candidate at its first stage rank and score.
    #[must_use]
    pub fn new(id: impl Into<String>, source: impl Into<String>, rank: usize, score: f64) -> Self {
        Self {
            id: id.into(),
            text: String::new(),
            source: source.into(),
            location: None,
            rank,
            score,
            vector_score: None,
            keyword_score: None,
            rerank_score: None,
            variants: Vec::new(),
            used: false,
            tokens: None,
        }
    }
    setters!(
        text: String, location: Option<String>, vector_score: Option<f64>, keyword_score: Option<f64>,
        rerank_score: Option<f64>, variants: Vec<String>, used: bool, tokens: Option<usize>,
    );
}

/// The pipeline stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RetrievalStage {
    /// Rewriting the query.
    Rewriting,
    /// The first stage.
    Retrieving,
    /// Reranking.
    Reranking,
    /// Done.
    #[default]
    Done,
}

/// Milliseconds per stage, drawn as the stage bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetrievalTimings {
    /// Rewriting.
    pub rewrite: Option<u64>,
    /// The first stage.
    pub retrieve: Option<u64>,
    /// Reranking.
    pub rerank: Option<u64>,
}

impl RetrievalTimings {
    /// The three timings.
    #[must_use]
    pub fn new(rewrite: Option<u64>, retrieve: Option<u64>, rerank: Option<u64>) -> Self {
        Self {
            rewrite,
            retrieve,
            rerank,
        }
    }
}

/// The trace.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetrievalDebuggerProps {
    /// The user's question.
    pub query: String,
    /// The query variants.
    pub variants: Vec<RetrievalVariant>,
    /// The first stage candidates.
    pub candidates: Vec<RetrievalCandidate>,
    /// Where the pipeline is.
    pub stage: RetrievalStage,
    /// Chunks sent to the model.
    pub top_k: usize,
    /// What failed.
    pub error: Option<String>,
    /// The stage that failed; the ones before it keep their results.
    pub error_stage: Option<RetrievalStage>,
    /// Per stage timings.
    pub timings: RetrievalTimings,
    /// The first stage's note (`Hybrid, k 10`).
    pub retriever: Option<String>,
    /// The reranker's note (`Cross-encoder`).
    pub reranker: Option<String>,
}

impl Default for RetrievalDebuggerProps {
    fn default() -> Self {
        Self {
            query: String::new(),
            variants: Vec::new(),
            candidates: Vec::new(),
            stage: RetrievalStage::Done,
            top_k: 5,
            error: None,
            error_stage: None,
            timings: RetrievalTimings::default(),
            retriever: None,
            reranker: None,
        }
    }
}

impl RetrievalDebuggerProps {
    setters!(
        query: String, variants: Vec<RetrievalVariant>, candidates: Vec<RetrievalCandidate>, stage: RetrievalStage,
        top_k: usize, error: Option<String>, error_stage: Option<RetrievalStage>, timings: RetrievalTimings,
        retriever: Option<String>, reranker: Option<String>,
    );

    fn first(&self) -> Vec<RetrievalCandidate> {
        let mut c = self.candidates.clone();
        c.sort_by_key(|x| x.rank);
        c
    }
    /// Reranking has landed: done, not failed at reranking, and scores came back.
    fn reranked(&self) -> bool {
        self.stage == RetrievalStage::Done
            && self.error_stage != Some(RetrievalStage::Reranking)
            && self.candidates.iter().any(|c| c.rerank_score.is_some())
    }
}

/// The reranked order: by rerank score, best first; chunks with none keep their first stage order after them.
#[must_use]
pub fn retrieval_reranked(candidates: &[RetrievalCandidate]) -> Vec<RetrievalCandidate> {
    let mut c = candidates.to_vec();
    c.sort_by(|a, b| match (a.rerank_score, b.rerank_score) {
        (Some(x), Some(y)) => y.total_cmp(&x).then(a.rank.cmp(&b.rank)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.rank.cmp(&b.rank),
    });
    c
}

/// How a chunk moved, in words: `up 5`, `down 1`, `same`.
#[must_use]
pub fn retrieval_movement(first: usize, now: usize) -> String {
    match first.cmp(&now) {
        std::cmp::Ordering::Greater => format!("up {}", first.saturating_sub(now)),
        std::cmp::Ordering::Less => format!("down {}", now.saturating_sub(first)),
        std::cmp::Ordering::Equal => "same".to_owned(),
    }
}

/// A retrieval trace viewer; see [`retrieval_debugger`].
#[must_use]
pub struct RetrievalDebugger {
    props: Value<RetrievalDebuggerProps>,
    selected: Bind<Option<String>>,
    variant: Bind<Option<String>>,
    on_retry: Option<Callback<()>>,
}

/// Show a retriever's trace from rewrite to rerank.
pub fn retrieval_debugger<M>(props: impl IntoValue<RetrievalDebuggerProps, M>) -> RetrievalDebugger {
    RetrievalDebugger {
        props: props.into_value(),
        selected: Bind::default_value(None),
        variant: Bind::default_value(None),
        on_retry: None,
    }
}

impl RetrievalDebugger {
    /// Bind the selected chunk.
    pub fn selected(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }
    /// The selected chunk at mount, kept by the element.
    pub fn default_selected(mut self, id: Option<String>) -> Self {
        self.selected = self.selected.with_default(id);
        self
    }
    /// Hear the selected chunk change.
    pub fn on_selected_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.selected = self.selected.on_change(f);
        self
    }
    /// Bind the chosen variant.
    pub fn variant(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.variant = self.variant.with_model(model);
        self
    }
    /// Hear the chosen variant change.
    pub fn on_variant_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.variant = self.variant.on_change(f);
        self
    }
    /// Run the trace again (the button shows after a failure or when done).
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// One row's height, so the lines between the columns meet the rows.
const ROW: f32 = 44.0;
/// Below this the board keeps only the reranked list.
const NARROW: f32 = 560.0;
/// The board grows to this height, then scrolls; only the rows in view (and a few around) are built.
const BOARD_MAX: f32 = 528.0;
/// Rows built beyond each edge of the view.
const ROW_MARGIN: usize = 4;
/// The column caption above the first row.
const CAPTION: f32 = 24.0;

/// The rows a scroll at `top` with a `view` tall viewport shows, with a margin: `lo..hi`.
fn rows_in_view(top: f32, view: f32) -> (usize, usize) {
    let at = |px: f32| usize::try_from(super::ingest_parts::whole(f64::from((px / ROW).floor().max(0.0)))).unwrap_or(0);
    let lo = at(top - CAPTION).saturating_sub(ROW_MARGIN);
    // Before the first measure the view is unknown: build a board's worth.
    let view = if view > 0.0 { view } else { BOARD_MAX };
    let hi = at(top + view).saturating_add(ROW_MARGIN).saturating_add(1);
    (lo, hi)
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<RetrievalDebuggerProps>,
    selected: once::UseModel<Option<String>>,
    variant: once::UseModel<Option<String>>,
    reranked: Computed<Vec<RetrievalCandidate>>,
    landed: Computed<bool>,
    narrow: Signal<bool>,
    /// Each chunk's line in the first stage list and in the reranked list, by id.
    places: Computed<Rc<HashMap<String, (usize, usize)>>>,
    /// The rows in view, `lo..hi`.
    window: Computed<(usize, usize)>,
    scroll: ScrollHandle,
    view_h: Signal<f32>,
}

impl Cx {
    /// Whether line `k` is in the window.
    fn shows(self, k: usize) -> bool {
        let (lo, hi) = self.window.get();
        (lo..hi).contains(&k)
    }
    fn dim(self, c: &RetrievalCandidate) -> bool {
        self.variant.get().flatten().is_some_and(|v| !c.variants.contains(&v))
    }
    fn select(self, id: String) {
        if self.selected.get_untracked().flatten().as_deref() == Some(id.as_str()) {
            self.selected.set(None);
        } else {
            self.selected.set(Some(id));
        }
    }
    /// Where `id` sits in the reranked list, 0-based.
    fn new_place(self, id: &str) -> Option<usize> {
        self.places.with(|p| p.get(id).map(|x| x.1))
    }
    /// Where `id` sits in the first stage list, 0-based (its line, whatever gaps or repeats its rank has).
    fn first_place(self, id: &str) -> Option<usize> {
        self.places.with(|p| p.get(id).map(|x| x.0))
    }
}

impl IntoElement for RetrievalDebugger {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let landed = Computed::new(move || data.with(RetrievalDebuggerProps::reranked));
            let reranked = Computed::new(move || data.with(|p| retrieval_reranked(&p.candidates)));
            let places = Computed::new(move || {
                let mut out: HashMap<String, (usize, usize)> = HashMap::new();
                data.with(|p| {
                    for (k, x) in p.first().iter().enumerate() {
                        out.entry(x.id.clone()).or_insert((k, 0));
                    }
                });
                reranked.with(|r| {
                    for (k, x) in r.iter().enumerate() {
                        if let Some(e) = out.get_mut(&x.id) {
                            e.1 = k;
                        }
                    }
                });
                Rc::new(out)
            });
            let scroll = ScrollHandle::new();
            let view_h = Signal::new(0.0_f32);
            let window = Computed::new(move || rows_in_view(scroll.offset().1, view_h.get()));
            let cx = Cx {
                c: use_chatcn(),
                data,
                selected: once::use_model(self.selected.clone()),
                variant: once::use_model(self.variant.clone()),
                reranked,
                landed,
                narrow: Signal::new(false),
                places,
                window,
                scroll,
                view_h,
            };
            let c = cx.c;
            // A selection or variant that left the data goes.
            let (selected, variant) = (cx.selected, cx.variant);
            let _prune = gui::watch(
                move || {
                    data.with(|p| {
                        (
                            p.candidates.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
                            p.variants.clone(),
                        )
                    })
                },
                move |(ids, vars), _| {
                    if selected.get_untracked().flatten().is_some_and(|s| !ids.contains(&s)) {
                        selected.set(None);
                    }
                    if variant
                        .get_untracked()
                        .flatten()
                        .is_some_and(|v| !vars.iter().any(|x| x.id == v))
                    {
                        variant.set(None);
                    }
                },
            );
            let retry = self.on_retry;
            let can_retry = retry.is_some();
            div()
                .named("retrieval-debugger")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .width(pct(100.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .background(move || c.get().card)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.lg)
                        .on_measured(move |gui::Placed { bounds: b, .. }| {
                            let n = b.width < NARROW;
                            if cx.narrow.get_untracked() != n {
                                cx.narrow.set(n);
                            }
                        })
                        .child(query_head(cx))
                        .child(show(
                            move || data.with(|p| !p.variants.is_empty()),
                            move || variants(cx),
                        ))
                        .child(failure(cx))
                        .child(board(cx))
                        .child(show(move || selected.get().flatten().is_some(), move || detail(cx))),
                )
                .child(show(
                    move || can_retry && data.with(|p| p.stage == RetrievalStage::Done || p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        div().display(Display::Flex).justify_content(Justify::End).child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("retrieval-debugger-retry")
                                .icon_size(14.0)
                                .child(icon(Icon::RotateCcw).aria_hidden(true))
                                .child(gui::text("Run again"))
                                .on_click(move |_| {
                                    if let Some(r) = &retry {
                                        let _called = r.call(());
                                    }
                                }),
                        )
                    },
                ))
                .into_element()
        })
        .into_element()
    }
}

fn section(c: ChatcnHandle) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(16.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
}

fn caption(c: ChatcnHandle, f: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(f)
        .text_size(11.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
}

/// Reads one stage's time from the timings.
type StageTime = fn(&RetrievalTimings) -> Option<u64>;

fn query_head(cx: Cx) -> Div {
    let Cx { c, data, .. } = cx;
    let stages: [(&'static str, RetrievalStage, StageTime); 3] = [
        ("Rewrite", RetrievalStage::Rewriting, |t| t.rewrite),
        ("Retrieve", RetrievalStage::Retrieving, |t| t.retrieve),
        ("Rerank", RetrievalStage::Reranking, |t| t.rerank),
    ];
    let total = move || {
        data.with(|p| {
            [p.timings.rewrite, p.timings.retrieve, p.timings.rerank]
                .into_iter()
                .flatten()
                .sum::<u64>()
        })
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding(16.0)
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .child(caption(c, || "Query".to_owned()))
                .child(
                    text_bound(move || match total() {
                        0 => String::new(),
                        n => format!("{n} ms"),
                    })
                    .named("retrieval-debugger-total")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            text_bound(move || data.with(|p| format!("“{}”", p.query)))
                .named("retrieval-debugger-query")
                .text_size(15.0)
                .font_weight(500),
        )
        .child(
            div()
                .named("retrieval-debugger-stages")
                .display(Display::Flex)
                .gap(4.0)
                .padding_top(4.0)
                .children(stages.map(|(label, stage, time)| {
                    let state = Computed::new(move || {
                        data.with(|p| {
                            if p.error_stage == Some(stage) {
                                3_u8
                            } else if p.stage > stage {
                                2
                            } else if p.stage == stage {
                                1
                            } else {
                                0
                            }
                        })
                    });
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .flex_grow(move || {
                            data.with(|p| {
                                time(&p.timings)
                                    .map_or(1.0, |ms| px32(fl(usize::try_from(ms).unwrap_or(usize::MAX)).max(1.0)))
                            })
                        })
                        .flex_basis(0.0)
                        .child(div().height(3.0).radius(1.5).background(move || {
                            let t = c.get();
                            Some(match state.get() {
                                3 => t.status.red.fg,
                                2 => t.fg_muted,
                                1 => t.accent,
                                _ => t.fill_active,
                            })
                        }))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(6.0)
                                .child(text_bound(move || label.to_owned()).text_size(11.0).font_weight(500))
                                .child(
                                    text_bound(move || {
                                        data.with(|p| match (state.get(), time(&p.timings)) {
                                            (3, _) => "failed".to_owned(),
                                            (1, _) => "running".to_owned(),
                                            (_, Some(ms)) => format!("{ms} ms"),
                                            _ => String::new(),
                                        })
                                    })
                                    .text_size(11.0)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle),
                                ),
                        )
                })),
        )
}

fn variants(cx: Cx) -> Div {
    let Cx { c, data, variant, .. } = cx;
    section(c)
        .named("retrieval-debugger-variants")
        .child(caption(c, move || {
            data.with(|p| format!("{} queries", p.variants.len()))
        }))
        .child(each(
            move || data.with(|p| p.variants.clone()),
            |v| v.id.clone(),
            move |row| {
                let i = Interaction::new();
                let on = move || variant.get().flatten().as_deref() == Some(row.key().as_str());
                let hits = Computed::new(move || {
                    let id = row.key();
                    data.with(|p| p.candidates.iter().filter(|c| c.variants.contains(&id)).count())
                });
                div()
                    .named("retrieval-debugger-variant")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || Some(if on() { gui::Toggled::True } else { gui::Toggled::False }))
                    .aria_label(move || {
                        let n = hits.get();
                        Some(row.with_item(|v| {
                            format!(
                                "{}: {}, {n} {}",
                                v.kind.label(),
                                v.text,
                                if n == 1 { "hit" } else { "hits" }
                            )
                        }))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(12.0)
                    .padding_x(6.0)
                    .min_height(28.0)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .background(move || {
                        if on() {
                            Some(c.get().fill_active)
                        } else {
                            i.hovered().then(|| c.get().fill_hover)
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        let id = row.key();
                        if variant.get_untracked().flatten().as_deref() == Some(id.as_str()) {
                            variant.set(None);
                        } else {
                            variant.set(Some(id));
                        }
                    })
                    .child(
                        text_bound(move || row.with_item(|v| v.kind.label().to_owned()))
                            .width(72.0)
                            .flex_shrink(0.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || row.with_item(|v| v.text.clone()))
                            .flex_grow(1.0)
                            .text_size(13.0),
                    )
                    .child(
                        text_bound(move || {
                            let n = hits.get();
                            format!("{n} {}", if n == 1 { "hit" } else { "hits" })
                        })
                        .text_size(11.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
}

fn failure(cx: Cx) -> impl IntoElement {
    let Cx { c, data, .. } = cx;
    show(
        move || data.with(|p| p.error.is_some()),
        move || {
            section(c)
                .flex_direction(FlexDirection::Row)
                .align_items(Align::Center)
                .icon_size(14.0)
                .child(
                    icon(Icon::CircleAlert)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.red.fg),
                )
                .child(
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                        .named("retrieval-debugger-error")
                        .role(Role::Status)
                        .text_size(13.0),
                )
        },
    )
}

/// A row's chrome: a pressed button that shows its chunk.
fn row_box(cx: Cx, name: &'static str, id: impl Fn() -> String + 'static, dim: impl Fn() -> bool + 'static) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let id = std::rc::Rc::new(id);
    let (id1, id2) = (id.clone(), id);
    let on = Computed::new(move || cx.selected.get().flatten().as_deref() == Some(id1().as_str()));
    let on = move || on.get();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_pressed(move || Some(if on() { gui::Toggled::True } else { gui::Toggled::False }))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(ROW)
        .padding_x(6.0)
        .radius(move || c.get().radius.sm)
        .cursor(Cursor::Pointer)
        .opacity(move || if dim() { 0.35 } else { 1.0 })
        .background(move || {
            if on() {
                Some(c.get().fill_active)
            } else {
                i.hovered().then(|| c.get().fill_hover)
            }
        })
        .transition(Properties::COLORS | Properties::OPACITY)
        .duration_ms(crate::motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| cx.select(id2()))
}

fn titles(c: ChatcnHandle, row: gui::component::Row<RetrievalCandidate, String>) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .icon_size(12.0)
                .child(
                    text_bound(move || row.with_item(|x| x.source.clone()))
                        .nowrap(true)
                        .text_size(13.0)
                        .font_weight(500),
                )
                .child(show(
                    move || row.with_item(|x| x.used),
                    move || icon(Icon::Check).aria_hidden(true).text_color(move || c.get().fg_muted),
                )),
        )
        .child(
            text_bound(move || row.with_item(|x| x.location.clone().unwrap_or_default()))
                .nowrap(true)
                .text_size(11.0)
                .text_color(move || c.get().fg_subtle),
        )
}

fn score_bar(
    c: ChatcnHandle,
    value: impl Fn() -> f64 + 'static,
    text: impl Fn() -> String + 'static,
    strong: impl Fn() -> bool + Copy + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .flex_shrink(0.0)
        .child(
            div()
                .width(32.0)
                .height(3.0)
                .radius(1.5)
                .background(move || Some(c.get().fill_active))
                .child(
                    div()
                        .height(3.0)
                        .radius(1.5)
                        .width(move || px(px32(value().clamp(0.0, 1.0)) * 32.0))
                        .background(move || Some(if strong() { c.get().fg } else { c.get().fg_muted })),
                ),
        )
        .child(
            text_bound(text)
                .width(40.0)
                .text_align(TextAlign::Right)
                .text_size(12.0)
                .font_weight(move || if strong() { 600 } else { 400 })
                .tabular_nums(true),
        )
}

fn first_column(cx: Cx) -> Div {
    let Cx { c, data, .. } = cx;
    let max = Computed::new(move || data.with(|p| p.candidates.iter().map(|x| x.score).fold(0.0_f64, f64::max)));
    let first = Computed::new(move || data.with(RetrievalDebuggerProps::first));
    div()
        .named("retrieval-debugger-first")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .child(
            caption(c, move || {
                data.with(|p| {
                    ["Retrieved".to_owned()]
                        .into_iter()
                        .chain(p.retriever.clone())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
            })
            .padding_bottom(6.0),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(move || px32(fl(data.with(|p| p.candidates.len()))) * ROW)
                .child(each(
                    // Windowed: only the lines in view are built, each placed at its line.
                    move || {
                        let (lo, hi) = cx.window.get();
                        first.with(|f| {
                            f.get(lo.min(f.len())..hi.min(f.len()))
                                .map(<[_]>::to_vec)
                                .unwrap_or_default()
                        })
                    },
                    |x| x.id.clone(),
                    move |row| first_row(cx, max, row),
                )),
        )
}

fn first_row(cx: Cx, max: Computed<f64>, row: gui::component::Row<RetrievalCandidate, String>) -> Div {
    let c = cx.c;
    row_box(
        cx,
        "retrieval-debugger-candidate",
        move || row.key(),
        move || row.with_item(|x| cx.dim(x)),
    )
    .position(Position::Absolute)
    .left(0.0)
    .right(0.0)
    .top(move || px32(fl(cx.first_place(&row.key()).unwrap_or_default())) * ROW)
    .aria_label(move || Some(row.with_item(|x| format!("{}. {}, score {:.3}", x.rank, x.source, x.score))))
    .child(
        text_bound(move || row.with_item(|x| x.rank.to_string()))
            .width(16.0)
            .text_size(11.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_subtle),
    )
    .child(titles(c, row))
    .child(score_bar(
        c,
        move || {
            let m = max.get();
            if m <= 0.0 { 0.0 } else { row.with_item(|x| x.score) / m }
        },
        move || row.with_item(|x| format!("{:.3}", x.score)),
        || false,
    ))
}

fn reranked_column(cx: Cx) -> Div {
    let Cx {
        c,
        data,
        landed,
        reranked,
        ..
    } = cx;
    let top_k = move || data.with(|p| p.top_k);
    div()
        .named("retrieval-debugger-reranked")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .child(
            caption(c, move || {
                data.with(|p| {
                    ["Reranked".to_owned()]
                        .into_iter()
                        .chain(p.reranker.clone())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
            })
            .padding_bottom(6.0),
        )
        .child(show(
            move || !landed.get(),
            move || {
                div().named("retrieval-debugger-waiting").padding_y(12.0).child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.error_stage == Some(RetrievalStage::Reranking) {
                                "Reranking failed; the first stage order stands.".to_owned()
                            } else if p.candidates.is_empty() {
                                "Nothing retrieved.".to_owned()
                            } else {
                                "Waiting for the reranker".to_owned()
                            }
                        })
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                )
            },
        ))
        .child(show(
            move || landed.get() || data.with(|p| p.stage == RetrievalStage::Reranking && !p.candidates.is_empty()),
            move || {
                let n = move || reranked.with(Vec::len);
                // While reranking, rows stand at their first stage place; when it lands they glide to the new one.
                let arrived = landed;
                let line_at = move |k: usize| px32(fl(k)) * ROW;
                div()
                    .position(Position::Relative)
                    .height(move || line_at(n()) + 24.0)
                    .child(each(
                        // Windowed: a row is built while its first or its reranked line is in view.
                        move || {
                            reranked.with(|r| {
                                r.iter()
                                    .enumerate()
                                    .filter(|(k, x)| cx.shows(*k) || cx.first_place(&x.id).is_some_and(|f| cx.shows(f)))
                                    .map(|(_, x)| x.clone())
                                    .collect::<Vec<_>>()
                            })
                        },
                        |x| x.id.clone(),
                        move |row| {
                            let place = Computed::new(move || cx.new_place(&row.key()).unwrap_or_default());
                            let mv =
                                move || row.with_item(|x| retrieval_movement(x.rank, place.get().saturating_add(1)));
                            let below = move || place.get() >= top_k();
                            row_box(
                                cx,
                                "retrieval-debugger-rerank-row",
                                move || row.key(),
                                move || row.with_item(|x| cx.dim(x)),
                            )
                            .position(Position::Absolute)
                            .left(0.0)
                            .right(0.0)
                            .top(move || {
                                let k = if arrived.get() {
                                    place.get()
                                } else {
                                    cx.first_place(&row.key()).unwrap_or_default()
                                };
                                line_at(k) + if k >= top_k() { 24.0 } else { 0.0 }
                            })
                            .transition(Properties::INSET | Properties::COLORS | Properties::OPACITY)
                            .duration_ms(if crate::motion::reduced() {
                                0.0
                            } else {
                                crate::motion::PANEL * 1000.0
                            })
                            .ease(crate::motion::EASE_IN_OUT)
                            .aria_label(move || {
                                Some(row.with_item(|x| {
                                    format!(
                                        "{}. {}, rerank score {:.2}, {}",
                                        place.get().saturating_add(1),
                                        x.source,
                                        x.rerank_score.unwrap_or_default(),
                                        mv()
                                    )
                                }))
                            })
                            .child(
                                text_bound(move || place.get().saturating_add(1).to_string())
                                    .width(16.0)
                                    .text_size(11.0)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(titles(c, row))
                            .child(
                                text_bound(move || {
                                    let m = mv();
                                    m.replace("up ", "↑ ").replace("down ", "↓ ").replace("same", "=")
                                })
                                .named("retrieval-debugger-move")
                                .aria_hidden(true)
                                .width(28.0)
                                .text_size(11.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(score_bar(
                                c,
                                move || row.with_item(|x| x.rerank_score.unwrap_or_default()),
                                move || {
                                    row.with_item(|x| x.rerank_score.map_or_else(String::new, |s| format!("{s:.2}")))
                                },
                                move || !below(),
                            ))
                        },
                    ))
                    .child(show(
                        move || n() > top_k(),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .left(0.0)
                                .right(0.0)
                                .top(move || line_at(top_k()) + 4.0)
                                .height(16.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .border_top(1.0)
                                        .border_color(move || c.get().border_strong),
                                )
                                .child(
                                    text_bound(move || format!("Top {} sent to the model", top_k()))
                                        .named("retrieval-debugger-cut")
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                        },
                    ))
            },
        ))
}

/// The lines from each chunk's first place to its reranked one, in a `w` wide gutter.
fn lines(cx: Cx, t: &ChatcnTokens) -> Vec<Figure> {
    let top_k = cx.data.with(|p| p.top_k);
    let sel = cx.selected.get().flatten();
    let w = 40.0;
    let (lo, hi) = cx.window.get();
    let near = move |k: usize| (lo..hi).contains(&k);
    cx.reranked.with(|r| {
        r.iter()
            .enumerate()
            .filter_map(|(k, x)| {
                let first = cx.first_place(&x.id).unwrap_or_default();
                (near(k) || near(first)).then_some((k, first, x))
            })
            .map(|(k, first, x)| {
                let y0 = px32(fl(first)) * ROW + ROW / 2.0 + 20.0;
                let y1 = px32(fl(k)) * ROW + ROW / 2.0 + 20.0 + if k >= top_k { 24.0 } else { 0.0 };
                let on = sel.as_deref() == Some(x.id.as_str());
                let path = gui::Path::builder()
                    .move_to(0.0, y0)
                    .cubic_to(w / 2.0, y0, w / 2.0, y1, w, y1);
                stroke(
                    path,
                    if on { t.fg } else { t.fg_faint },
                    if on { 2.0 } else { 1.0 },
                    None,
                )
            })
            .collect()
    })
}

fn board(cx: Cx) -> Div {
    let Cx {
        c,
        data,
        landed,
        narrow,
        ..
    } = cx;
    section(c)
        .named("retrieval-debugger-board")
        .child(show(
            move || data.with(|p| p.candidates.is_empty() && p.stage >= RetrievalStage::Reranking),
            move || {
                text_bound(|| "Nothing retrieved. Try a broader query or another retriever.".to_owned())
                    .named("retrieval-debugger-empty")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| !p.candidates.is_empty()),
            move || {
                let (scroll, view_h) = (cx.scroll, cx.view_h);
                div()
                    .named("retrieval-debugger-scroll")
                    .max_height(BOARD_MAX)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&scroll)
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        if (view_h.get_untracked() - b.height).abs() > 0.5 {
                            view_h.set(b.height);
                        }
                    })
                    .display(Display::Flex)
                    .child(show(move || !narrow.get(), move || first_column(cx)))
                    .child(show(
                        move || !narrow.get(),
                        move || {
                            div()
                                .width(40.0)
                                .flex_shrink(0.0)
                                .position(Position::Relative)
                                .child(show(
                                    move || landed.get(),
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .inset(0.0)
                                            .aria_hidden(true)
                                            .pass_through()
                                            .animation(
                                                crate::motion::fade_in(crate::motion::DISCLOSE)
                                                    .delay(crate::motion::PANEL),
                                            )
                                            .child(
                                                canvas(move || lines(cx, &c.get()))
                                                    .position(Position::Absolute)
                                                    .inset(0.0),
                                            )
                                    },
                                ))
                        },
                    ))
                    .child(reranked_column(cx))
            },
        ))
}

fn marked(t: &ChatcnTokens, text: &str, terms: &[String]) -> Vec<Span> {
    highlight_chunk_terms(text, terms)
        .into_iter()
        .map(|(s, hit)| {
            if hit {
                span(s)
                    .text_color(t.fg)
                    .underline(true)
                    .underline_offset(3.0)
                    .background(t.fill_active)
                    .radius(2.0)
            } else {
                span(s).text_color(t.fg_muted)
            }
        })
        .collect()
}

fn detail(cx: Cx) -> Div {
    let Cx { c, data, selected, .. } = cx;
    let chunk = Computed::new(move || {
        let id = selected.get().flatten();
        data.with(|p| id.and_then(|id| p.candidates.iter().find(|x| x.id == id).cloned()))
    });
    let terms = Computed::new(move || {
        data.with(|p| {
            let mut t = query_terms(&p.query);
            for v in &p.variants {
                for w in query_terms(&v.text) {
                    if !t.contains(&w) {
                        t.push(w);
                    }
                }
            }
            t
        })
    });
    let cell = move |label: &'static str, value: Box<dyn Fn() -> String>| {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .child(caption(c, move || label.to_owned()))
            .child(text_bound(value).text_size(13.0).font_weight(500).tabular_nums(true))
    };
    let opt = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), |v| format!("{v:.2}"));
    section(c)
        .named("retrieval-debugger-detail")
        .role(Role::Region)
        .aria_label("Selected chunk")
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(8.0)
                .child(
                    text_bound(move || chunk.with(|x| x.as_ref().map(|x| x.source.clone())).unwrap_or_default())
                        .text_size(13.0)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || {
                        chunk
                            .with(|x| x.as_ref().and_then(|x| x.location.clone()))
                            .unwrap_or_default()
                    })
                    .flex_grow(1.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                )
                .child(
                    text_bound(move || {
                        if chunk.with(|x| x.as_ref().is_some_and(|x| x.used)) {
                            "✓ Used in the answer".to_owned()
                        } else {
                            "Not used".to_owned()
                        }
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            text_spans(move || {
                let t = c.get();
                terms.with(|terms| chunk.with(|x| x.as_ref().map(|x| marked(&t, &x.text, terms)).unwrap_or_default()))
            })
            .named("retrieval-debugger-text")
            .text_size(13.0)
            .line_height(22.0),
        )
        .child(
            div()
                .display(Display::Flex)
                .gap(12.0)
                .child(cell(
                    "First stage",
                    Box::new(move || {
                        chunk
                            .with(|x| x.as_ref().map(|x| format!("#{} · {:.3}", x.rank, x.score)))
                            .unwrap_or_default()
                    }),
                ))
                .child(cell(
                    "Vector",
                    Box::new(move || chunk.with(|x| opt(x.as_ref().and_then(|x| x.vector_score)))),
                ))
                .child(cell(
                    "Keyword",
                    Box::new(move || chunk.with(|x| opt(x.as_ref().and_then(|x| x.keyword_score)))),
                ))
                .child(cell(
                    "Rerank",
                    Box::new(move || {
                        let id = selected.get().flatten().unwrap_or_default();
                        let place = if cx.landed.get() { cx.new_place(&id) } else { None };
                        chunk.with(|x| match (x.as_ref().and_then(|x| x.rerank_score), place) {
                            (Some(s), Some(k)) => format!("#{} · {s:.2}", k.saturating_add(1)),
                            _ => "—".to_owned(),
                        })
                    }),
                ))
                .child(cell(
                    "Tokens",
                    Box::new(move || {
                        chunk.with(|x| {
                            x.as_ref()
                                .and_then(|x| x.tokens)
                                .map_or_else(|| "—".to_owned(), |n| n.to_string())
                        })
                    }),
                )),
        )
        .child(
            text_bound(move || {
                chunk.with(|x| {
                    let ids = x.as_ref().map(|x| x.variants.clone()).unwrap_or_default();
                    let names: Vec<String> = data.with(|p| {
                        p.variants
                            .iter()
                            .filter(|v| ids.contains(&v.id))
                            .map(|v| v.kind.label().to_owned())
                            .collect()
                    });
                    if names.is_empty() {
                        String::new()
                    } else {
                        format!("Found by {}", names.join(", "))
                    }
                })
            })
            .named("retrieval-debugger-found-by")
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle),
        )
}
