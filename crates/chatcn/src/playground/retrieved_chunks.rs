//! Retrieved chunks: what the retriever handed the model, for RAG debugging. Each passage with its source and
//! location, similarity as a bar and a figure, the query terms it matched, its token count and whether the answer
//! used it. A cutoff grays out weak matches.
//!
//! Terms are the query's content words, stop words dropped, longest first, and match at the start of words (refund
//! lights up refunds); `terms` chooses them instead, multi-word ones too. With a threshold, chunks under it step
//! back to lighter grays and every bar shows a tick at the cutoff; in score order the weak chunks are together, so
//! a labelled dashed separator marks the cut, and in rank order each weak one says so.
//!
//! An ordered list; rank, similarity and Not used are spoken where they are drawn as marks. Show more is a button
//! with its expanded state, shown only when the passage is long enough to be clamped. Source paths dim the
//! directory and keep the file name whole. Nothing moves but colour; while retrieving, the header shows the kit's
//! one shimmer label and the skeletons hold still.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{Row, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, Model, Role, Signal, Span, Toggled, div, icon, span, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{group_digits, narrow};
use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// One retrieved passage.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct RetrievedChunk {
    /// Unique among the chunks.
    pub id: String,
    /// The passage.
    pub text: String,
    /// Its source path or title.
    pub source: String,
    /// A link to the source.
    pub href: Option<String>,
    /// Where in the source (`p. 3, Limits by plan`).
    pub location: Option<String>,
    /// Similarity, 0 to 1.
    pub score: f64,
    /// Its token count.
    pub tokens: Option<u64>,
    /// Whether the answer drew on it.
    pub used: Option<bool>,
    /// The retriever's rank, from 1 (its place in the list by default).
    pub rank: Option<usize>,
}

// Total equality (the score's bits), so chunks are list items the engine can compare.
impl PartialEq for RetrievedChunk {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
            && self.text == o.text
            && self.source == o.source
            && self.href == o.href
            && self.location == o.location
            && self.score.to_bits() == o.score.to_bits()
            && self.tokens == o.tokens
            && self.used == o.used
            && self.rank == o.rank
    }
}
impl Eq for RetrievedChunk {}

impl RetrievedChunk {
    /// Chunk `id` from `source` reading `text` at similarity `score`.
    #[must_use]
    pub fn new(id: impl Into<String>, source: impl Into<String>, text: impl Into<String>, score: f64) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            text: text.into(),
            score,
            ..Self::default()
        }
    }

    setters!(
        href: Option<String>,
        location: Option<String>,
        tokens: Option<u64>,
        used: Option<bool>,
        rank: Option<usize>,
    );
}

/// The order chunks show in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChunkSort {
    /// The retriever's order.
    Rank,
    /// Highest similarity first.
    #[default]
    Score,
}

const STOP_WORDS: &[&str] = &[
    "a", "about", "after", "all", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by", "can", "could",
    "did", "do", "does", "for", "from", "had", "has", "have", "how", "i", "if", "in", "into", "is", "it", "its", "me",
    "my", "no", "not", "of", "on", "or", "our", "should", "so", "than", "that", "the", "their", "them", "then",
    "there", "these", "they", "this", "to", "was", "we", "were", "what", "when", "where", "which", "who", "why",
    "will", "with", "would", "you", "your",
];

/// The content words of a query, stop words and repeats dropped, longest first.
#[must_use]
pub fn query_terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in query.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_' && c != '\'') {
        let w = w
            .trim_matches(|c: char| c == '-' || c == '\'' || c == '_')
            .to_lowercase();
        if w.chars().count() < 2 || STOP_WORDS.contains(&w.as_str()) || out.contains(&w) {
            continue;
        }
        out.push(w);
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    out
}

/// `text` split into plain and matched runs: a term matches at the start of a word, case aside, longest term
/// first; multi-word terms match across their spaces.
#[must_use]
pub fn highlight_chunk_terms(text: &str, terms: &[String]) -> Vec<(String, bool)> {
    let mut terms: Vec<Vec<char>> = terms
        .iter()
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.to_lowercase().chars().collect())
        .collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut push = |s: String, hit: bool| match out.last_mut() {
        Some((last, h)) if *h == hit => last.push_str(&s),
        _ => out.push((s, hit)),
    };
    let mut i = 0;
    while i < chars.len() {
        let at_word = i == 0 || lower.get(i.wrapping_sub(1)).is_none_or(|p| !p.is_alphanumeric());
        let hit = at_word
            .then(|| {
                terms.iter().find(|t| {
                    lower
                        .get(i..i.saturating_add(t.len()))
                        .is_some_and(|w| w == t.as_slice())
                })
            })
            .flatten();
        match hit {
            Some(t) => {
                push(chars.iter().skip(i).take(t.len()).collect(), true);
                i = i.saturating_add(t.len());
            }
            None => {
                push(chars.get(i).map(|c| c.to_string()).unwrap_or_default(), false);
                i = i.saturating_add(1);
            }
        }
    }
    out
}

/// Retrieved chunks being built.
#[must_use = "the list does nothing until placed"]
pub struct RetrievedChunks {
    chunks: Value<Vec<RetrievedChunk>>,
    query: Value<String>,
    terms: Value<Option<Vec<String>>>,
    threshold: Value<Option<f64>>,
    sort: Bind<ChunkSort>,
    line_clamp: u16,
    loading: Value<bool>,
    error: Value<Option<String>>,
    on_retry: Option<Callback<()>>,
    on_select: Option<Callback<RetrievedChunk>>,
    empty: Value<String>,
    title: Value<String>,
    max_height: Option<f32>,
}

/// The chunks `chunks`.
pub fn retrieved_chunks<M>(chunks: impl IntoValue<Vec<RetrievedChunk>, M>) -> RetrievedChunks {
    RetrievedChunks {
        chunks: chunks.into_value(),
        query: Value::Fixed(String::new()),
        terms: Value::Fixed(None),
        threshold: Value::Fixed(None),
        sort: Bind::default_value(ChunkSort::Score),
        line_clamp: 3,
        loading: Value::Fixed(false),
        error: Value::Fixed(None),
        on_retry: None,
        on_select: None,
        empty: Value::Fixed(String::new()),
        title: Value::Fixed("Retrieved chunks".to_owned()),
        max_height: None,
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

impl RetrievedChunks {
    value_setter!(
        /// The query, shown in the header; its content words light up.
        query: String,
        /// Light these up instead.
        terms: Option<Vec<String>>,
        /// The similarity cutoff.
        threshold: Option<f64>,
        /// Skeleton chunks and a Retrieving label.
        loading: bool,
        /// What failed and how to fix it.
        error: Option<String>,
        /// What replaces the no results message.
        empty: String,
        /// The header's label.
        title: String,
    );

    /// The order is the caller's.
    pub fn sort(mut self, m: impl Into<Model<ChunkSort>>) -> Self {
        self.sort = self.sort.with_model(m);
        self
    }

    /// The order at the start (score).
    pub fn default_sort(mut self, s: ChunkSort) -> Self {
        self.sort = self.sort.with_default(s);
        self
    }

    /// Hears the order change.
    pub fn on_sort_change(mut self, f: impl Fn(ChunkSort) + 'static) -> Self {
        self.sort = self.sort.on_change(f);
        self
    }

    /// Lines before Show more (3).
    pub fn line_clamp(mut self, n: u16) -> Self {
        self.line_clamp = n.max(1);
        self
    }

    /// Shows Retry search with the error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Makes each source a button, called with its chunk.
    pub fn on_chunk_select(mut self, f: impl Fn(RetrievedChunk) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// The list scrolls inside this height, px.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = Some(px);
        self
    }
}

#[derive(Clone)]
struct Cx {
    c: ChatcnHandle,
    me: Rc<RetrievedChunks>,
    sort: UseModel<ChunkSort>,
    width: Signal<f32>,
}

impl Cx {
    fn chunks(&self) -> Vec<RetrievedChunk> {
        crate::read(&self.me.chunks)
    }

    /// The chunks in their shown order, ranks filled in from the retriever's order.
    fn shown(&self) -> Vec<RetrievedChunk> {
        let mut v: Vec<RetrievedChunk> = self
            .chunks()
            .into_iter()
            .enumerate()
            .map(|(k, mut c)| {
                c.rank = c.rank.or(Some(k.saturating_add(1)));
                c
            })
            .collect();
        match self.sort.get().unwrap_or_default() {
            ChunkSort::Rank => v.sort_by_key(|c| c.rank),
            ChunkSort::Score => v.sort_by(|a, b| b.score.total_cmp(&a.score)),
        }
        v
    }

    fn terms(&self) -> Vec<String> {
        crate::read(&self.me.terms).unwrap_or_else(|| query_terms(&crate::read(&self.me.query)))
    }

    fn weak(&self, c: &RetrievedChunk) -> bool {
        crate::read(&self.me.threshold).is_some_and(|t| c.score < t)
    }
}

impl IntoElement for RetrievedChunks {
    fn into_element(self) -> Element {
        let me = Rc::new(self);
        once::component(move || {
            let cx = Cx {
                c: use_chatcn(),
                sort: once::use_model(me.sort.clone()),
                me: me.clone(),
                width: Signal::new(f32::MAX),
            };
            let c = cx.c;
            let w = cx.width;
            let (l1, l2, rest) = (cx.clone(), cx.clone(), cx.clone());
            let body = show(move || crate::read(&l1.me.loading), move || skeleton(l2.c)).or_else(move || {
                let (e1, e2, n1, n2, i1) = (rest.clone(), rest.clone(), rest.clone(), rest.clone(), rest.clone());
                show(
                    move || crate::read(&e1.me.error).is_some(),
                    move || error_box(e2.clone()),
                )
                .or_else(move || {
                    let (n1, n2, i1) = (n1.clone(), n2.clone(), i1.clone());
                    show(move || n1.chunks().is_empty(), move || empty_box(n2.clone()))
                        .or_else(move || items(i1.clone()))
                })
            });
            let head = cx;
            div()
                .named("retrieved-chunks")
                .role(Role::Region)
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
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (w.get_untracked() - b.width).abs() > 0.5 {
                        w.set(b.width);
                    }
                })
                .child(header(head))
                .child(body)
        })
        .into_element()
    }
}

/// The ordered list of chunks.
fn items(cx: Cx) -> Div {
    let list = cx.clone();
    let max_height = cx.me.max_height;
    let d = div()
        .named("retrieved-chunks-list")
        .role(Role::List)
        .aria_label("Retrieved chunks")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            move || list.shown(),
            |c: &RetrievedChunk| c.id.clone(),
            move |row| chunk(cx.clone(), row),
        ));
    match max_height {
        Some(h) => d.max_height(h).overflow_y(Overflow::Scroll),
        None => d,
    }
}

/// The title (a shimmer while retrieving), the query, the counts and the order switch.
fn header(cx: Cx) -> Div {
    let c = cx.c;
    let (t, l, q, n, s1, s2) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let title = move || crate::read(&t.me.title);
    let counts = move || {
        let v = n.chunks();
        if v.is_empty() {
            return String::new();
        }
        let tokens: u64 = v.iter().filter_map(|c| c.tokens).sum();
        let used = v.iter().filter(|c| c.used == Some(true)).count();
        let chunks = if v.len() == 1 {
            "1 chunk".to_owned()
        } else {
            format!("{} chunks", v.len())
        };
        format!("{chunks}, {} tokens, {used} used", group_digits(tokens))
    };
    let order = |which: ChunkSort, label: &'static str| {
        let (on, set) = (s1.clone(), s2.clone());
        let i = Interaction::new();
        let is_on = Rc::new(move || on.sort.get() == Some(which));
        let (o1, o2, o3) = (is_on.clone(), is_on.clone(), is_on);
        div()
            .named("retrieved-chunks-order")
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .aria_label(label)
            .aria_pressed(move || Some(if o1() { Toggled::True } else { Toggled::False }))
            .height(24.0)
            .padding_x(8.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || c.get().radius.sm)
            .text_size(12.0)
            .cursor(Cursor::Pointer)
            .text_color(move || if o2() { c.get().fg } else { c.get().fg_muted })
            .background(move || o3().then(|| c.get().card))
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| set.sort.set(which))
            .child(gui::text(label))
    };
    let has_query = move || !crate::read(&q.me.query).is_empty();
    let q2 = cx;
    let loading = move || crate::read(&l.me.loading);
    div()
        .named("retrieved-chunks-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .child(
                    div().text_size(13.0).font_weight(600).child(
                        show(loading, || gui::text("Retrieving").shimmer(motion::shimmer()))
                            .or_else(move || text_bound(title.clone())),
                    ),
                )
                .child(show(has_query, move || {
                    let (q2, q3) = (q2.clone(), q2.clone());
                    text_bound(move || format!("\u{201c}{}\u{201d}", crate::read(&q2.me.query)))
                        .named("retrieved-chunks-query")
                        .aria_label(move || Some(format!("Query: {}", crate::read(&q3.me.query))))
                        .text_size(12.0)
                        .truncate(true)
                        .min_width(0.0)
                        .text_color(move || c.get().fg_subtle)
                })),
        )
        .child(
            text_bound(counts)
                .named("retrieved-chunks-counts")
                .text_size(12.0)
                .tabular_nums(true)
                .nowrap(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .role(Role::Group)
                .aria_label("Order")
                .display(Display::Flex)
                .flex_shrink(0.0)
                .gap(2.0)
                .padding(2.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().fill)
                .child(order(ChunkSort::Rank, "Rank"))
                .child(order(ChunkSort::Score, "Score")),
        )
}

/// A passage as spans: matched terms underlined in full ink, the rest in `base`.
fn spans(t: &ChatcnTokens, text: &str, terms: &[String], base: gui::Color) -> Vec<Span> {
    highlight_chunk_terms(text, terms)
        .into_iter()
        .map(|(s, hit)| {
            if hit {
                span(s).text_color(t.fg).underline(true).underline_offset(3.0)
            } else {
                span(s).text_color(base)
            }
        })
        .collect()
}

/// One chunk.
fn chunk(cx: Cx, row: Row<RetrievedChunk, String>) -> Div {
    let c = cx.c;
    let (w1, w2, w3, w4, w5) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let weak = Rc::new(move || row.with_item(|ch| w1.weak(ch)));
    let (wk1, wk2, wk3, wk4) = (weak.clone(), weak.clone(), weak.clone(), weak);
    // In score order the cut sits above the first weak chunk.
    let first_below = move || {
        w2.sort.get() == Some(ChunkSort::Score)
            && row.with_item(|ch| w2.weak(ch))
            && w2
                .shown()
                .iter()
                .find(|x| w2.weak(x))
                .is_some_and(|x| x.id == row.key())
    };
    let below_count = Rc::new(move || w3.chunks().iter().filter(|x| w3.weak(x)).count());
    let rank_label = move || w4.sort.get() == Some(ChunkSort::Rank) && row.with_item(|ch| w4.weak(ch));
    let open = Signal::new(false);
    let clamp = cx.me.line_clamp;
    let width = cx.width;
    // Shown only when the passage is long enough to be clamped at this width (13 px text, about 7 px a char).
    let clamped = move || {
        let per_line = ((width.get() - 64.0).max(80.0) / 7.0).floor();
        let lines: f32 = row.with_item(|ch| {
            ch.text
                .split('\n')
                .map(|l| {
                    (u16::try_from(l.chars().count()).map_or(f32::MAX, f32::from) / per_line)
                        .ceil()
                        .max(1.0)
                })
                .sum()
        });
        lines > f32::from(clamp)
    };
    let select = cx.me.on_select.clone();
    let source_text = {
        let wk = wk1;
        move || {
            row.with_item(|ch| {
                let (dir, file) = match ch.source.rfind('/') {
                    Some(k) => (
                        ch.source.get(..=k).unwrap_or("").to_owned(),
                        ch.source.get(k.saturating_add(1)..).unwrap_or("").to_owned(),
                    ),
                    None => (String::new(), ch.source.clone()),
                };
                let t = c.get();
                let ink = if wk() { t.fg_subtle } else { t.fg };
                vec![
                    span(dir).text_color(t.fg_subtle),
                    span(file).text_color(ink).font_weight(500),
                ]
            })
        }
    };
    let source = text_spans(source_text).truncate(true).min_width(0.0).text_size(13.0);
    let source: Div = match select {
        Some(f) => {
            let i = Interaction::new();
            div()
                .named("retrieved-chunks-source")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(row.with_item(|ch| format!("Open {}", ch.source))))
                .min_width(0.0)
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    let _ = f.call(row.item_untracked());
                })
                .child(source)
        }
        None => div().named("retrieved-chunks-source").min_width(0.0).child(source),
    };
    let th = cx.clone();
    let bar = div()
        .named("retrieved-chunks-bar")
        .aria_hidden(true)
        .position(Position::Relative)
        .width(64.0)
        .height(4.0)
        .radius(2.0)
        .background(move || c.get().fill_active)
        .child(
            div()
                .height(4.0)
                .radius(2.0)
                .width(move || pct(narrow(row.with_item(|ch| ch.score.clamp(0.0, 1.0))) * 100.0))
                .background(move || if wk2() { c.get().fg_faint } else { c.get().fg }),
        )
        .child(show(move || crate::read(&th.me.threshold).is_some(), {
            let th = cx.clone();
            move || {
                let th = th.clone();
                div()
                    .named("retrieved-chunks-tick")
                    .position(Position::Absolute)
                    .top(-3.0)
                    .width(1.0)
                    .height(10.0)
                    .background(move || c.get().fg_subtle)
                    .left(move || pct(narrow(crate::read(&th.me.threshold).unwrap_or(0.0).clamp(0.0, 1.0)) * 100.0))
            }
        }));
    let terms = cx;
    let body = text_spans(move || {
        let t = c.get();
        let base = if wk3() { t.fg_subtle } else { t.fg_muted };
        row.with_item(|ch| spans(&t, &ch.text, &terms.terms(), base))
    })
    .named("retrieved-chunks-text")
    .text_size(13.0)
    .line_clamp(move || if open.get() { u16::MAX } else { clamp });
    div()
        .named("retrieved-chunks-item")
        .role(Role::ListItem)
        .aria_label(move || {
            Some(row.with_item(|ch| {
                let rank = ch.rank.map(|r| format!("Rank {r}, ")).unwrap_or_default();
                let used = match ch.used {
                    Some(true) => ", used",
                    Some(false) => ", not used",
                    None => "",
                };
                format!("{rank}similarity {:.2}{used}", ch.score)
            }))
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(show(first_below, move || {
            let b = below_count.clone();
            let w = w5.clone();
            div()
                .named("retrieved-chunks-cutoff")
                .role(Role::Splitter)
                .aria_label(move || {
                    let below_count = &b;
                    Some(format!(
                        "Cutoff {:.2}, {} below",
                        crate::read(&w.me.threshold).unwrap_or(0.0),
                        below_count()
                    ))
                })
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(16.0)
                .padding_y(6.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .child(text_bound({
                    let w = w5.clone();
                    move || format!("Cutoff {:.2}", crate::read(&w.me.threshold).unwrap_or(0.0))
                }))
                .child(dashes(c))
                .child(text_bound({
                    let below_count = below_count.clone();
                    move || format!("{} below", below_count())
                }))
        }))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .padding_left(16.0)
                .padding_right(16.0)
                .padding_y(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || row.with_item(|ch| ch.rank.map(|r| r.to_string()).unwrap_or_default()))
                                .aria_hidden(true)
                                .text_size(12.0)
                                .tabular_nums(true)
                                .min_width(14.0)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            icon(Icon::File)
                                .aria_hidden(true)
                                .size(14.0)
                                .flex_shrink(0.0)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(source)
                        .child(
                            text_bound(move || row.with_item(|ch| ch.location.clone().unwrap_or_default()))
                                .text_size(12.0)
                                .truncate(true)
                                .min_width(0.0)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(div().flex_grow(1.0))
                        .child(show(rank_label, move || {
                            gui::text("Below cutoff")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                        }))
                        .child(show(
                            move || row.with_item(|ch| ch.used == Some(true)),
                            move || {
                                div()
                                    .named("retrieved-chunks-used")
                                    .aria_hidden(true)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .icon_size(12.0)
                                    .text_size(12.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg)
                                    .child(icon(Icon::Check))
                                    .child(gui::text("Used"))
                            },
                        ))
                        .child(
                            text_bound(move || {
                                row.with_item(|ch| {
                                    ch.tokens
                                        .map(|t| format!("{} tok", group_digits(t)))
                                        .unwrap_or_default()
                                })
                            })
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle),
                        )
                        .child(bar)
                        .child(
                            text_bound(move || row.with_item(|ch| format!("{:.2}", ch.score)))
                                .aria_hidden(true)
                                .text_size(12.0)
                                .font_weight(600)
                                .tabular_nums(true)
                                .text_color(move || if wk4() { c.get().fg_subtle } else { c.get().fg }),
                        ),
                )
                .child(body.margin_left(22.0))
                .child(
                    div()
                        .margin_left(22.0)
                        .display(move || if clamped() { Display::Flex } else { Display::None })
                        .child(
                            button(ButtonVariant::Link, ButtonSize::Xs)
                                .named("retrieved-chunks-more")
                                .padding_x(0.0)
                                .aria_expanded(move || Some(open.get()))
                                .child(text_bound(move || {
                                    if open.get() { "Show less" } else { "Show more" }.to_owned()
                                }))
                                .on_click(move |_| open.update(|o| *o = !*o)),
                        ),
                ),
        )
}

/// A dashed rule that fills its row: one clipped run of dashes (the engine draws no dashed borders).
fn dashes(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .child(
            gui::text("- ".repeat(400))
                .nowrap(true)
                .text_size(10.0)
                .text_color(move || c.get().border_strong),
        )
}

/// What failed, and Retry search.
fn error_box(cx: Cx) -> Div {
    let c = cx.c;
    let words = cx.clone();
    div()
        .named("retrieved-chunks-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .gap(10.0)
        .padding(16.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .icon_size(14.0)
                .text_size(13.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleAlert).aria_hidden(true).margin_top(2.0))
                .child(text_bound(move || crate::read(&words.me.error).unwrap_or_default())),
        )
        .when_some(cx.me.on_retry.clone(), |d, f| {
            d.child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("retrieved-chunks-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry search")
                    .on_click(move |_| {
                        let _ = f.call(());
                    }),
            )
        })
}

/// No results.
fn empty_box(cx: Cx) -> Div {
    let c = cx.c;
    div()
        .named("retrieved-chunks-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding(24.0)
        .align_items(Align::Center)
        .text_align(TextAlign::Center)
        .child(text_bound({
            let cx = cx.clone();
            move || {
                let e = crate::read(&cx.me.empty);
                if e.is_empty() { "No passages matched".to_owned() } else { e }
            }
        })
        .text_size(14.0)
        .font_weight(500))
        .child(show(
            move || crate::read(&cx.me.empty).is_empty(),
            move || {
                gui::text("Lower the similarity cutoff or rephrase the query, and check that the documents finished indexing.")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// Skeleton chunks in the final layout; they hold still.
fn skeleton(c: ChatcnHandle) -> Element {
    (0..3)
        .fold(div().named("retrieved-chunks-skeleton").aria_hidden(true), |d, _| {
            d.child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding(16.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .width(180.0)
                            .height(12.0)
                            .radius(4.0)
                            .background(move || c.get().fill),
                    )
                    .child(
                        div()
                            .width(pct(100.0))
                            .height(10.0)
                            .radius(4.0)
                            .background(move || c.get().fill),
                    )
                    .child(
                        div()
                            .width(pct(70.0))
                            .height(10.0)
                            .radius(4.0)
                            .background(move || c.get().fill),
                    ),
            )
        })
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_drop_stop_words_and_run_longest_first() {
        assert_eq!(
            query_terms("Can I restore a branch to a point in time from 9 days ago on the Launch plan?"),
            // Equal lengths keep the query's order.
            ["restore", "branch", "launch", "point", "time", "days", "plan", "ago"]
        );
    }

    #[test]
    fn terms_match_at_word_starts_and_across_spaces() {
        let terms = vec!["refund".to_owned(), "point in time".to_owned()];
        let runs = highlight_chunk_terms("Refunds and point in time restore; prefund", &terms);
        let hits: Vec<&str> = runs.iter().filter(|(_, h)| *h).map(|(s, _)| s.as_str()).collect();
        assert_eq!(hits, ["Refund", "point in time"]);
        let joined: String = runs.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(joined, "Refunds and point in time restore; prefund", "no text is lost");
    }
}
