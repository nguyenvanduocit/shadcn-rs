//! A document as the retriever sees it: chunk boundaries tinted over the text in two alternating hues, overlap
//! shaded twice and underlined, the token count at each chunk start, a ruler of every chunk, and the nearest
//! vectors of the chunk you select.
//!
//! Chunks are character offsets (Unicode scalar values) into the extracted text, as text splitters return them.
//! Tokens are estimated (a quarter of the characters, rounded up) when a chunk has none. The text is a windowed list
//! of paragraphs, so a long document builds only what is in view; jumps scroll it to the chunk's paragraph.
//! Neighbors are the app's: it fetches them for the selected chunk (`on_selected_change`) and passes them in.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Callback, Color, Computed, Div, Element, FocusHandle, Icon, Key, NamedKey, Role, Span, Toggled, div,
    span, text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button, skeleton};

use super::ingest_parts::{col, count, glyph, panel, percent, quiet, row, widen};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// The text the offsets point into.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChunkDocument {
    /// Its title.
    pub title: String,
    /// The extracted text.
    pub text: String,
    /// Where it came from (`handbook/refunds.md`).
    pub source: Option<String>,
}

impl ChunkDocument {
    /// A document with its title and text.
    #[must_use]
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            source: None,
        }
    }
    setters!(source: Option<String>);
}

/// One chunk: a range of characters.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Chunk {
    /// Stable id.
    pub id: String,
    /// First character.
    pub start: usize,
    /// One past the last character.
    pub end: usize,
    /// Its token count; estimated when `None`.
    pub tokens: Option<u32>,
}

impl Chunk {
    /// The chunk `id` over characters `start..end`.
    #[must_use]
    pub fn new(id: impl Into<String>, start: usize, end: usize) -> Self {
        Self {
            id: id.into(),
            start,
            end,
            tokens: None,
        }
    }
    setters!(tokens: Option<u32>);

    /// Its tokens, or the estimate: a quarter of its characters, rounded up.
    #[must_use]
    pub fn token_count(&self) -> u32 {
        self.tokens
            .unwrap_or_else(|| u32::try_from(self.end.saturating_sub(self.start).div_ceil(4)).unwrap_or(u32::MAX))
    }
}

/// A nearest vector of the selected chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChunkNeighbor {
    /// Stable id.
    pub id: String,
    /// Similarity in thousandths (840 is 0.84).
    pub score: u16,
    /// Its text.
    pub text: String,
    /// Where it came from; "This document" when it is one of these chunks.
    pub source: Option<String>,
    /// Where in its source (`Refunds › Create a refund`).
    pub location: Option<String>,
    /// One of these chunks: pressing it jumps there.
    pub chunk_id: Option<String>,
}

impl ChunkNeighbor {
    /// A neighbor with its id, score in thousandths and text.
    #[must_use]
    pub fn new(id: impl Into<String>, score: u16, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            score,
            text: text.into(),
            source: None,
            location: None,
            chunk_id: None,
        }
    }
    setters!(source: Option<String>, location: Option<String>, chunk_id: Option<String>);
}

/// How the chunks are tinted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChunkTone {
    /// Two chart hues.
    #[default]
    Color,
    /// Grays.
    Mono,
}

/// The document, its chunks and the neighbor search.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChunkInspectorProps {
    /// The text the offsets point into.
    pub document: ChunkDocument,
    /// The chunks, in order.
    pub chunks: Vec<Chunk>,
    /// The selected chunk's nearest vectors.
    pub neighbors: Vec<ChunkNeighbor>,
    /// The neighbor search is running.
    pub neighbors_loading: bool,
    /// The neighbor search failed, and how to fix it.
    pub neighbors_error: Option<String>,
    /// The document is loading.
    pub loading: bool,
    /// The document failed to load, and how to fix it.
    pub error: Option<String>,
    /// Flags chunks above it as over the limit.
    pub token_limit: Option<u32>,
    /// Two hues or grays.
    pub tone: ChunkTone,
    /// The text area's height.
    pub height: f32,
    /// Retry the neighbor search.
    pub on_retry_neighbors: Option<Callback<()>>,
    /// Retry loading the document.
    pub on_retry: Option<Callback<()>>,
}

impl Default for ChunkInspectorProps {
    fn default() -> Self {
        Self {
            document: ChunkDocument::default(),
            chunks: Vec::new(),
            neighbors: Vec::new(),
            neighbors_loading: false,
            neighbors_error: None,
            loading: false,
            error: None,
            token_limit: None,
            tone: ChunkTone::Color,
            height: 500.0,
            on_retry_neighbors: None,
            on_retry: None,
        }
    }
}

impl ChunkInspectorProps {
    setters!(
        document: ChunkDocument, chunks: Vec<Chunk>, neighbors: Vec<ChunkNeighbor>, neighbors_loading: bool,
        neighbors_error: Option<String>, loading: bool, error: Option<String>, token_limit: Option<u32>,
        tone: ChunkTone, height: f32,
    );

    /// Retry the neighbor search; adds Retry to its error.
    #[must_use]
    pub fn on_retry_neighbors(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry_neighbors = Some(Callback::new(move |()| f()));
        self
    }
    /// Retry loading the document; adds Retry to its error.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The chunk inspector.
#[must_use]
pub struct ChunkInspector {
    props: Value<ChunkInspectorProps>,
    selected: Bind<Option<String>>,
}

/// Show a document as the retriever sees it.
pub fn chunk_inspector<M>(props: impl IntoValue<ChunkInspectorProps, M>) -> ChunkInspector {
    ChunkInspector {
        props: props.into_value(),
        selected: Bind::default_value(None),
    }
}

impl ChunkInspector {
    /// The selected chunk is the caller's, both ways.
    pub fn selected_id(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }
    /// The selection starts at `id`, kept by the element.
    pub fn default_selected_id(mut self, id: Option<String>) -> Self {
        self.selected = self.selected.with_default(id);
        self
    }
    /// Hears the selection change (fetch its neighbors here).
    pub fn on_selected_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.selected = self.selected.on_change(Callback::new(f));
        self
    }
}

/// One run of text inside a paragraph with the chunks covering it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Piece {
    text: String,
    /// Indices of the chunks covering it, in order.
    cover: Vec<usize>,
    /// The chunk starting here, as `(index, tokens)`.
    starts: Vec<(usize, u32)>,
}

/// The text split into paragraphs of pieces, plus the paragraph each chunk starts in.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Laid {
    paragraphs: Vec<Vec<Piece>>,
    start_paragraph: Vec<usize>,
}

/// Lay `text` out: paragraphs split at blank lines; inside each, runs split at every chunk boundary.
pub(crate) fn lay(text: &str, chunks: &[Chunk]) -> Laid {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    // Paragraph ranges in characters.
    let mut paras: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    let mut i = 0;
    while i < n {
        if chars.get(i) == Some(&'\n') && chars.get(i.saturating_add(1)) == Some(&'\n') {
            paras.push((from, i));
            while chars.get(i) == Some(&'\n') {
                i = i.saturating_add(1);
            }
            from = i;
        } else {
            i = i.saturating_add(1);
        }
    }
    paras.push((from, n));
    let clamp = |x: usize| x.min(n);
    let mut cuts: Vec<usize> = chunks.iter().flat_map(|c| [clamp(c.start), clamp(c.end)]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut start_paragraph = vec![0; chunks.len()];
    for (k, c) in chunks.iter().enumerate() {
        let s = clamp(c.start);
        let p = paras
            .iter()
            .position(|(a, b)| s >= *a && s < (*b).max(a.saturating_add(1)))
            .unwrap_or_else(|| {
                paras
                    .iter()
                    .position(|(a, _)| *a > s)
                    .map_or(paras.len().saturating_sub(1), |p| p.saturating_sub(0))
            });
        if let Some(slot) = start_paragraph.get_mut(k) {
            *slot = p;
        }
    }
    let paragraphs = paras
        .iter()
        .map(|&(a, b)| {
            let mut edges: Vec<usize> = std::iter::once(a)
                .chain(cuts.iter().copied().filter(|&x| x > a && x < b))
                .chain(std::iter::once(b))
                .collect();
            edges.dedup();
            let mut pieces: Vec<Piece> = Vec::new();
            for w in edges.windows(2) {
                let (s, e) = match w {
                    [s, e] => (*s, *e),
                    _ => continue,
                };
                let cover: Vec<usize> = chunks
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| clamp(c.start) <= s && clamp(c.end) >= e && c.end > c.start)
                    .map(|(k, _)| k)
                    .collect();
                let starts = chunks
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| clamp(c.start) == s && c.end > c.start)
                    .map(|(k, c)| (k, c.token_count()))
                    .collect();
                pieces.push(Piece {
                    text: chars.get(s..e).unwrap_or_default().iter().collect(),
                    cover,
                    starts,
                });
            }
            // A chunk starting at the paragraph's very end (an empty run) still shows its marker.
            if pieces.is_empty() {
                pieces.push(Piece {
                    text: String::new(),
                    cover: Vec::new(),
                    starts: Vec::new(),
                });
            }
            pieces
        })
        .collect();
    Laid {
        paragraphs,
        start_paragraph,
    }
}

/// Characters chunk `a` shares with chunk `b`.
fn shared(a: &Chunk, b: &Chunk) -> usize {
    a.end.min(b.end).saturating_sub(a.start.max(b.start))
}

/// Chunks, mean tokens and the overlap share of the text, for the header.
fn stats(chunks: &[Chunk], text_len: usize) -> (usize, u64, u64) {
    let n = chunks.len();
    let tokens: u64 = chunks.iter().map(|c| u64::from(c.token_count())).sum();
    let avg = tokens.checked_div(u64::try_from(n).unwrap_or(0)).unwrap_or(0);
    let overlap: usize = chunks
        .windows(2)
        .map(|w| match w {
            [a, b] => shared(a, b),
            _ => 0,
        })
        .sum();
    (n, avg, percent(widen(overlap), widen(text_len)))
}

pub(crate) fn hue(t: &ChatcnTokens, tone: ChunkTone, k: usize) -> Color {
    match (tone, k % 2) {
        (ChunkTone::Color, 0) => t.status.blue.fg,
        (ChunkTone::Color, _) => t.status.green.fg,
        (ChunkTone::Mono, 0) => t.fg_muted,
        (ChunkTone::Mono, _) => t.fg_subtle,
    }
}

const PARA: f32 = 64.0;

impl IntoElement for ChunkInspector {
    #[expect(clippy::too_many_lines, reason = "one element's tree, read top to bottom")]
    fn into_element(self) -> Element {
        let Self { props, selected } = self;
        once::component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || crate::read(&live));
            let chunks = Computed::new(move || data.with(|p| Rc::new(p.chunks.clone())));
            let laid = Computed::new(move || data.with(|p| Rc::new(lay(&p.document.text, &p.chunks))));
            let selected = once::use_model(selected);
            let sel_index = move || {
                let id = selected.get().flatten()?;
                chunks.with(|c| c.iter().position(|x| x.id == id))
            };
            let over = move |k: usize| {
                data.with(|p| {
                    p.token_limit
                        .is_some_and(|lim| p.chunks.get(k).is_some_and(|c| c.token_count() > lim))
                })
            };
            let list = ListState::new(PARA);
            let focus_ruler: gui::Signal<Option<usize>> = gui::Signal::new(None);
            let pick = move |k: usize| {
                if let Some(id) = chunks.with_untracked(|c| c.get(k).map(|x| x.id.clone())) {
                    selected.set(Some(id));
                    if let Some(p) = laid.with_untracked(|l| l.start_paragraph.get(k).copied()) {
                        list.scroll_to_row(u64::try_from(p).unwrap_or(0));
                    }
                }
            };
            let n = move || chunks.with(|c| c.len());
            let handlers = props;
            let retry_now: Rc<dyn Fn(bool)> = Rc::new(move |doc| {
                let p = gui::untrack(|| crate::read(&handlers));
                let f = if doc { p.on_retry } else { p.on_retry_neighbors };
                if let Some(f) = f {
                    let _called = f.call(());
                }
            });

            // Header: title, source and stats; then the ruler.
            let header = col(12.0)
                .padding(16.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    row(12.0)
                        .align_items(Align::Start)
                        .child(
                            col(2.0)
                                .flex_grow(1.0)
                                .child(
                                    text_bound(move || data.with(|p| p.document.title.clone()))
                                        .role(Role::Heading)
                                        .font_weight(600)
                                        .text_size(14.0)
                                        .truncate(true),
                                )
                                .child(show(
                                    move || data.with(|p| p.document.source.is_some()),
                                    move || {
                                        row(6.0)
                                            .text_color(move || c.get().fg_muted)
                                            .child(glyph(Icon::FileText, 12.0))
                                            .child(
                                                quiet(c, move || {
                                                    data.with(|p| p.document.source.clone().unwrap_or_default())
                                                })
                                                .truncate(true),
                                            )
                                    },
                                )),
                        )
                        .child(show(
                            move || n() > 0,
                            move || {
                                quiet(c, move || {
                                    data.with(|p| {
                                        let (n, avg, ov) = stats(&p.chunks, p.document.text.chars().count());
                                        format!("{n} chunks · {avg} avg tokens · {ov}% overlap")
                                    })
                                })
                                .named("chunk-inspector-stats")
                            },
                        )),
                )
                .child(show(
                    move || n() > 0 && data.with(|p| !p.loading && p.error.is_none()),
                    move || {
                        row(2.0)
                            .named("chunk-inspector-ruler")
                            .role(Role::Toolbar)
                            .aria_label(move || Some(data.with(|p| format!("Chunks of {}", p.document.title))))
                            .child(each(
                                move || {
                                    chunks.with(|c| {
                                        c.iter().enumerate().map(|(k, x)| (k, x.id.clone())).collect::<Vec<_>>()
                                    })
                                },
                                |(_, id)| id.clone(),
                                move |r| {
                                    let k = move || r.with_item(|(k, _)| *k);
                                    let on = move || sel_index() == Some(k());
                                    let handle = FocusHandle::new();
                                    let _focus = gui::watch(
                                        move || focus_ruler.get(),
                                        move |want, _| {
                                            if *want == Some(gui::untrack(k)) {
                                                handle.focus();
                                            }
                                        },
                                    );
                                    let i = Interaction::new();
                                    div()
                                        .named("chunk-inspector-tick")
                                        .interaction(i)
                                        .role(Role::Button)
                                        .track_focus(handle)
                                        .tab_stop(move || on() || (sel_index().is_none() && k() == 0))
                                        .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                                        .aria_label(move || {
                                            let k = k();
                                            let tokens = chunks.with(|c| c.get(k).map_or(0, Chunk::token_count));
                                            Some(if over(k) {
                                                format!(
                                                    "Chunk {}, {tokens} tokens, over the limit",
                                                    k.saturating_add(1)
                                                )
                                            } else {
                                                format!("Chunk {}, {tokens} tokens", k.saturating_add(1))
                                            })
                                        })
                                        .flex_basis(0.0)
                                        .flex_grow(move || {
                                            let k = k();
                                            chunks.with(|c| {
                                                c.get(k).map_or(1.0, |x| {
                                                    super::ingest_parts::narrow(widen(
                                                        x.end.saturating_sub(x.start).max(1),
                                                    ))
                                                })
                                            })
                                        })
                                        .height(10.0)
                                        .radius(2.0)
                                        .cursor(Cursor::Pointer)
                                        .background(move || {
                                            let t = c.get();
                                            let tone = data.with(|p| p.tone);
                                            let base = if over(k()) {
                                                t.status.amber.fg
                                            } else {
                                                hue(&t, tone, k())
                                            };
                                            if on() { base } else { base.opacity(0.35) }
                                        })
                                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        .on_click(move |_| pick(gui::untrack(k)))
                                        .on_key_down(move |e| {
                                            let k = gui::untrack(k);
                                            let last = gui::untrack(n).saturating_sub(1);
                                            let to = match e.key {
                                                Key::Named(NamedKey::ArrowRight) => k.saturating_add(1).min(last),
                                                Key::Named(NamedKey::ArrowLeft) => k.saturating_sub(1),
                                                Key::Named(NamedKey::Home) => 0,
                                                Key::Named(NamedKey::End) => last,
                                                Key::Named(NamedKey::Enter | NamedKey::Space) => k,
                                                _ => return false,
                                            };
                                            pick(to);
                                            focus_ruler.set(Some(to));
                                            true
                                        })
                                },
                            ))
                    },
                ));

            // The text: a windowed list of paragraphs.
            let body = chunked_text(c, &list, laid, move || data.with(|p| p.tone), sel_index, over)
                .named("chunk-inspector-text")
                .role(Role::Document)
                .aria_label(move || Some(data.with(|p| p.document.title.clone())))
                .focusable()
                .height(move || data.with(|p| p.height));

            // The side panel: the selected chunk's facts, then its neighbors.
            let side_retry = retry_now.clone();
            let side = col(0.0)
                .named("chunk-inspector-side")
                .width(300.0)
                .flex_shrink(0.0)
                .border_left(1.0)
                .border_color(move || c.get().border)
                .child(show(
                    move || sel_index().is_none(),
                    move || {
                        quiet(c, || {
                            "Select a chunk to see its size, overlap and nearest neighbors.".into()
                        })
                        .padding(16.0)
                        .named("chunk-inspector-none")
                    },
                ))
                .child(show(
                    move || sel_index().is_some(),
                    move || {
                        let retry = side_retry.clone();
                        let k = move || sel_index().unwrap_or(0);
                        let chunk = move || {
                            chunks
                                .with(|c| c.get(k()).cloned())
                                .unwrap_or_else(|| Chunk::new("", 0, 0))
                        };
                        let fact = |name: &'static str, value: Box<dyn Fn() -> String>| {
                            col(2.0)
                                .child(quiet(c, move || name.to_owned()))
                                .child(text_bound(value).tabular_nums(true).named("chunk-inspector-fact"))
                        };
                        col(0.0)
                            .child(
                                col(12.0)
                                    .padding(16.0)
                                    .border_bottom(1.0)
                                    .border_color(move || c.get().border)
                                    .child(
                                        row(4.0)
                                            .child(
                                                text_bound(move || format!("Chunk {}", k().saturating_add(1)))
                                                    .named("chunk-inspector-title")
                                                    .font_weight(600),
                                            )
                                            .child(quiet(c, move || format!("of {}", n())).flex_grow(1.0))
                                            .child(
                                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                                    .child(glyph(Icon::ChevronLeft, 14.0))
                                                    .into_div()
                                                    .named("chunk-inspector-prev")
                                                    .aria_label("Previous chunk")
                                                    .unavailable(move || k() == 0)
                                                    .on_click(move |_| pick(gui::untrack(k).saturating_sub(1))),
                                            )
                                            .child(
                                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                                    .child(glyph(Icon::ChevronRight, 14.0))
                                                    .into_div()
                                                    .named("chunk-inspector-next")
                                                    .aria_label("Next chunk")
                                                    .unavailable(move || k().saturating_add(1) >= n())
                                                    .on_click(move |_| {
                                                        let next = gui::untrack(k).saturating_add(1);
                                                        if next < gui::untrack(n) {
                                                            pick(next);
                                                        }
                                                    }),
                                            ),
                                    )
                                    .child(show(
                                        move || over(k()),
                                        move || {
                                            row(6.0)
                                                .named("chunk-inspector-over")
                                                .text_size(12.0)
                                                .text_color(move || c.get().status.amber.fg)
                                                .child(glyph(Icon::TriangleAlert, 13.0))
                                                .child(text_bound(move || {
                                                    format!(
                                                        "Over the {} token limit; the model truncates it",
                                                        data.with(|p| p.token_limit.unwrap_or(0))
                                                    )
                                                }))
                                        },
                                    ))
                                    .child(
                                        div()
                                            .display(Display::Grid)
                                            .grid_columns(gui::style::Tracks::repeat(2, gui::Track::Fr(1.0)))
                                            .gap(12.0)
                                            .child(fact(
                                                "Tokens",
                                                Box::new(move || count(u64::from(chunk().token_count()))),
                                            ))
                                            .child(fact(
                                                "Characters",
                                                Box::new(move || {
                                                    let x = chunk();
                                                    count(u64::try_from(x.end.saturating_sub(x.start)).unwrap_or(0))
                                                }),
                                            ))
                                            .child(fact(
                                                "Offsets",
                                                Box::new(move || {
                                                    let x = chunk();
                                                    format!(
                                                        "{} to {}",
                                                        count(u64::try_from(x.start).unwrap_or(0)),
                                                        count(u64::try_from(x.end).unwrap_or(0))
                                                    )
                                                }),
                                            ))
                                            .child(fact(
                                                "Overlap",
                                                Box::new(move || {
                                                    let k = k();
                                                    chunks.with(|all| {
                                                        let me = all.get(k);
                                                        let mut lines = Vec::new();
                                                        for (j, other) in [(k.checked_sub(1)), k.checked_add(1)]
                                                            .into_iter()
                                                            .flatten()
                                                            .filter_map(|j| all.get(j).map(|o| (j, o)))
                                                        {
                                                            let s = me.map_or(0, |m| shared(m, other));
                                                            if s > 0 {
                                                                lines.push(format!(
                                                                    "{s} with chunk {}",
                                                                    j.saturating_add(1)
                                                                ));
                                                            }
                                                        }
                                                        if lines.is_empty() {
                                                            "None".to_owned()
                                                        } else {
                                                            lines.join("\n")
                                                        }
                                                    })
                                                }),
                                            )),
                                    ),
                            )
                            .child(neighbors(c, data, chunks, pick, retry))
                    },
                ));

            let doc_retry = retry_now;
            panel(c, "chunk-inspector")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.document.title.clone())))
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .child(header)
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        col(10.0)
                            .named("chunk-inspector-loading")
                            .padding(16.0)
                            .children([90.0, 80.0, 95.0, 60.0].map(|w| skeleton().height(12.0).width(pct(w))))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.error.is_some()),
                    move || {
                        let retry = doc_retry.clone();
                        col(10.0)
                            .named("chunk-inspector-error")
                            .role(Role::Alert)
                            .padding(16.0)
                            .child(
                                text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(show(
                                move || data.with(|p| p.on_retry.is_some()),
                                move || {
                                    let retry = retry.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Retry"))
                                        .into_div()
                                        .named("chunk-inspector-retry")
                                        .on_click(move |_| retry(true))
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.error.is_none() && p.chunks.is_empty()),
                    move || {
                        quiet(c, || "No chunks yet. Chunk the document to inspect it.".into())
                            .padding(16.0)
                            .named("chunk-inspector-empty")
                    },
                ))
                .child(
                    row(0.0)
                        .align_items(Align::Stretch)
                        .display(move || {
                            if data.with(|p| !p.loading && p.error.is_none() && !p.chunks.is_empty()) {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        })
                        .child(div().flex_grow(1.0).flex_basis(0.0).min_width(0.0).child(body))
                        .child(side),
                )
        })
        .into_element()
    }
}

/// The text as a windowed list of paragraphs: each chunk tinted in its hue (stronger when `sel` covers it), overlap
/// tinted twice and underlined, and a mono marker with the chunk's number and tokens at each chunk start. Shared
/// with the chunking config's preview.
pub(crate) fn chunked_text(
    c: ChatcnHandle,
    list: &ListState,
    laid: Computed<Rc<Laid>>,
    tone: impl Fn() -> ChunkTone + Copy + 'static,
    sel: impl Fn() -> Option<usize> + Copy + 'static,
    over: impl Fn(usize) -> bool + Copy + 'static,
) -> Div {
    let para = move |r: ListRow| {
        text_spans(move || {
            let t = c.get();
            let tone = tone();
            let sel = sel();
            let i = usize::try_from(r.index()).unwrap_or(usize::MAX);
            laid.with(|l| {
                let mut out: Vec<Span> = Vec::new();
                for piece in l.paragraphs.get(i).map(Vec::as_slice).unwrap_or_default() {
                    for &(k, tokens) in &piece.starts {
                        out.push(
                            span(format!(" ● {}·{tokens} ", k.saturating_add(1)))
                                .font_family(c.mono())
                                .text_size(11.0)
                                .text_color(if over(k) { t.status.amber.fg } else { hue(&t, tone, k) })
                                .background(t.fill),
                        );
                        out.push(span(" "));
                    }
                    let mut s = span(piece.text.clone());
                    let lit = sel.is_some_and(|k| piece.cover.contains(&k));
                    if let Some(&k) = piece.cover.first() {
                        let alpha = if lit { 0.32 } else { 0.12 };
                        let alpha = if piece.cover.len() > 1 { alpha + 0.12 } else { alpha };
                        s = s.background(hue(&t, tone, k).opacity(alpha));
                    }
                    if piece.cover.len() > 1 {
                        s = s.underline(true);
                    }
                    out.push(s);
                }
                out
            })
        })
        .named("chunk-inspector-paragraph")
        .text_size(13.0)
        .line_height(1.9)
        .padding_x(16.0)
        .padding_y(8.0)
    };
    virtual_each(
        list,
        move || laid.with(|l| u64::try_from(l.paragraphs.len()).unwrap_or(0)),
        |i| i,
        para,
    )
}

/// The nearest neighbors: rank, source, location, score bar, a two-line excerpt; a neighbor in this document jumps.
fn neighbors(
    c: ChatcnHandle,
    data: Computed<ChunkInspectorProps>,
    chunks: Computed<Rc<Vec<Chunk>>>,
    pick: impl Fn(usize) + Copy + 'static,
    retry: Rc<dyn Fn(bool)>,
) -> Div {
    col(10.0)
        .named("chunk-inspector-neighbors")
        .padding(16.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    text("Nearest neighbors")
                        .font_weight(500)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(quiet(c, || "Cosine".into())),
        )
        .child(show(
            move || data.with(|p| p.neighbors_loading),
            move || {
                col(8.0)
                    .named("chunk-inspector-neighbors-loading")
                    .children((0..3).map(|_| skeleton().height(40.0)))
            },
        ))
        .child(show(
            move || data.with(|p| !p.neighbors_loading && p.neighbors_error.is_some()),
            move || {
                let retry = retry.clone();
                col(8.0)
                    .named("chunk-inspector-neighbors-error")
                    .child(
                        text_bound(move || data.with(|p| p.neighbors_error.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(show(
                        move || data.with(|p| p.on_retry_neighbors.is_some()),
                        move || {
                            let retry = retry.clone();
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(text("Retry"))
                                .into_div()
                                .named("chunk-inspector-neighbors-retry")
                                .on_click(move |_| retry(false))
                        },
                    ))
            },
        ))
        .child(show(
            move || data.with(|p| !p.neighbors_loading && p.neighbors_error.is_none()),
            move || {
                col(12.0).role(Role::List).aria_label("Nearest neighbors").child(each(
                    move || data.with(|p| p.neighbors.iter().cloned().enumerate().collect::<Vec<_>>()),
                    |(_, x)| x.id.clone(),
                    move |r| {
                        let jump = move || {
                            let target = r.with_item(|(_, x)| x.chunk_id.clone())?;
                            chunks.with(|c| c.iter().position(|x| x.id == target))
                        };
                        let go = move || {
                            if let Some(k) = gui::untrack(jump) {
                                pick(k);
                            }
                        };
                        row(10.0)
                            .named("chunk-inspector-neighbor")
                            .role(move || if jump().is_some() { Role::Button } else { Role::ListItem })
                            .focusable()
                            .tab_stop(move || jump().is_some())
                            .cursor(move || {
                                if jump().is_some() {
                                    Cursor::Pointer
                                } else {
                                    Cursor::Default
                                }
                            })
                            .align_items(Align::Start)
                            .aria_label(move || {
                                Some(r.with_item(|(i, x)| {
                                    let source = x.source.clone().unwrap_or_else(|| "This document".into());
                                    format!("{}. {source}, score {}", i.saturating_add(1), score_text(x.score))
                                }))
                            })
                            .on_click(move |_| go())
                            .on_key_down(move |e| match e.key {
                                Key::Named(NamedKey::Enter | NamedKey::Space) if gui::untrack(jump).is_some() => {
                                    go();
                                    true
                                }
                                _ => false,
                            })
                            .child(quiet(c, move || r.with_item(|(i, _)| i.saturating_add(1).to_string())).width(14.0))
                            .child(
                                col(2.0)
                                    .flex_grow(1.0)
                                    .child(
                                        row(8.0)
                                            .child(
                                                text_bound(move || {
                                                    r.with_item(|(_, x)| {
                                                        x.source.clone().unwrap_or_else(|| "This document".into())
                                                    })
                                                })
                                                .font_weight(500)
                                                .text_size(12.0)
                                                .truncate(true)
                                                .flex_grow(1.0),
                                            )
                                            .child(
                                                div()
                                                    .width(32.0)
                                                    .height(3.0)
                                                    .radius(999.0)
                                                    .overflow(Overflow::Hidden)
                                                    .background(move || c.get().fill)
                                                    .child(
                                                        div()
                                                            .width(pct(100.0))
                                                            .height(pct(100.0))
                                                            .background(move || c.get().fg_muted)
                                                            .translate_x(move || {
                                                                Calc::fraction(
                                                                    f32::from(r.with_item(|(_, x)| x.score.min(1000)))
                                                                        / 1000.0
                                                                        - 1.0,
                                                                )
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                text_bound(move || r.with_item(|(_, x)| score_text(x.score)))
                                                    .text_size(12.0)
                                                    .font_weight(600)
                                                    .tabular_nums(true),
                                            ),
                                    )
                                    .child(quiet(c, move || {
                                        r.with_item(|(_, x)| {
                                            x.location
                                                .clone()
                                                .or_else(|| {
                                                    x.chunk_id.as_ref().and_then(|id| {
                                                        chunks
                                                            .with(|c| c.iter().position(|y| &y.id == id))
                                                            .map(|k| format!("Chunk {}", k.saturating_add(1)))
                                                    })
                                                })
                                                .unwrap_or_default()
                                        })
                                    }))
                                    .child(quiet(c, move || r.with_item(|(_, x)| x.text.clone())).line_clamp(2)),
                            )
                    },
                ))
            },
        ))
}

/// A score in thousandths as two decimals (`0.84`).
fn score_text(score: u16) -> String {
    let s = score.min(1000);
    let hundredths = (u32::from(s) + 5) / 10;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_splits_at_boundaries_and_marks_overlap() {
        let text = "abcdefghij\n\nklmnop";
        let chunks = vec![Chunk::new("a", 0, 6), Chunk::new("b", 4, 14)];
        let l = lay(text, &chunks);
        assert_eq!(l.paragraphs.len(), 2);
        assert_eq!(l.start_paragraph, vec![0, 0]);
        let first: Vec<(String, Vec<usize>)> = l
            .paragraphs
            .first()
            .map(|p| p.iter().map(|x| (x.text.clone(), x.cover.clone())).collect())
            .unwrap_or_default();
        assert_eq!(
            first,
            vec![
                ("abcd".into(), vec![0]),
                ("ef".into(), vec![0, 1]),
                ("ghij".into(), vec![1])
            ]
        );
        assert_eq!(stats(&chunks, 18), (2, 2, 11));
        assert_eq!(score_text(840), "0.84");
        assert_eq!(score_text(1000), "1.00");
        assert_eq!(Chunk::new("x", 0, 9).token_count(), 3);
        // Multi-byte characters are counted as characters.
        let l = lay("éé\u{1F600}x", &[Chunk::new("a", 1, 3)]);
        let texts: Vec<String> = l.paragraphs.iter().flatten().map(|p| p.text.clone()).collect();
        assert_eq!(texts, ["é", "é\u{1F600}", "x"]);
    }
}
