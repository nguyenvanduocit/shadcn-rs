//! A search box with keyword, semantic and hybrid modes. Each result carries both raw scores; the box fuses them
//! with the semantic weight, so moving the weight reranks without another request, and every row says why it
//! ranked: the words it matched, its similarity, or the two shares behind its fused score.
//!
//! Keys: Enter in the field runs the search (never while an input method composes), Escape clears it, the arrows
//! move between modes and move the weight by 5%. Tab goes field, modes, weight, filters, then results.

use gui::component::once::{self, UseModel};
use gui::component::{each, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, KeyEvent, Live, Model, NamedKey, Role, Signal, Span, TextField, div,
    icon, span, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, Orientation, button, input, slider, toggle_group, toggle_group_item};

use crate::playground::{highlight_chunk_terms, query_terms};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// Which scores rank the results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HybridMode {
    /// Exact words only.
    Keyword,
    /// Meaning only.
    Semantic,
    /// Both, mixed by the weight.
    #[default]
    Hybrid,
}

impl HybridMode {
    const ALL: [Self; 3] = [Self::Keyword, Self::Semantic, Self::Hybrid];

    fn id(self) -> &'static str {
        match self {
            Self::Keyword => "keyword",
            Self::Semantic => "semantic",
            Self::Hybrid => "hybrid",
        }
    }

    fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }
}

/// Where the request is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HybridStatus {
    /// Results are current.
    #[default]
    Idle,
    /// A search is running.
    Loading,
    /// The search failed.
    Error,
}

/// One result with both raw scores.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HybridResult {
    /// Unique id.
    pub id: String,
    /// Title.
    pub title: String,
    /// A passage from it.
    pub snippet: String,
    /// Where it lives (`Sheets / Ridership 2026`).
    pub source: Option<String>,
    /// Its type, matched by the filters' ids.
    pub kind: Option<String>,
    /// Keyword score, 0 to 1.
    pub keyword: f64,
    /// Semantic similarity, 0 to 1.
    pub semantic: f64,
}

impl HybridResult {
    /// A result with its two scores.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, keyword: f64, semantic: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            snippet: String::new(),
            source: None,
            kind: None,
            keyword,
            semantic,
        }
    }
    setters!(snippet: String, source: Option<String>, kind: Option<String>);
}

/// A type filter.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HybridFilter {
    /// Matches [`HybridResult::kind`].
    pub id: String,
    /// What it shows.
    pub label: String,
}

impl HybridFilter {
    /// A filter.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Every string the box shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HybridSearchBoxLabels {
    /// The landmark's and field's name.
    pub search: String,
    /// The field's placeholder.
    pub placeholder: String,
    /// The clear button.
    pub clear: String,
    /// The mode group's name.
    pub modes: String,
    /// Keyword mode.
    pub keyword: String,
    /// Semantic mode.
    pub semantic: String,
    /// Hybrid mode.
    pub hybrid: String,
    /// The weight's keyword end.
    pub exact_words: String,
    /// The weight's semantic end.
    pub meaning: String,
    /// The filter group's name.
    pub filters: String,
    /// After a count of one.
    pub result: String,
    /// After any other count.
    pub results: String,
    /// While searching.
    pub searching: String,
    /// The retry button.
    pub retry: String,
    /// While the index builds.
    pub building: String,
    /// No keyword match.
    pub no_keyword: String,
    /// Nothing close in meaning.
    pub no_semantic: String,
    /// Nothing above the threshold.
    pub no_hybrid: String,
    /// The offer of another mode, before its name (`Try`).
    pub try_mode: String,
}

impl Default for HybridSearchBoxLabels {
    fn default() -> Self {
        Self {
            search: "Search".into(),
            placeholder: "Search the knowledge base".into(),
            clear: "Clear search".into(),
            modes: "Search mode".into(),
            keyword: "Keyword".into(),
            semantic: "Semantic".into(),
            hybrid: "Hybrid".into(),
            exact_words: "Exact words".into(),
            meaning: "Meaning".into(),
            filters: "Filter by type".into(),
            result: "result".into(),
            results: "results".into(),
            searching: "Searching".into(),
            retry: "Retry".into(),
            building: "The index is building. Search opens when it is ready.".into(),
            no_keyword: "No result shares a word with the query.".into(),
            no_semantic: "Nothing is close enough in meaning.".into(),
            no_hybrid: "Nothing scores above the threshold.".into(),
            try_mode: "Try".into(),
        }
    }
}

impl HybridSearchBoxLabels {
    fn mode(&self, m: HybridMode) -> &str {
        match m {
            HybridMode::Keyword => &self.keyword,
            HybridMode::Semantic => &self.semantic,
            HybridMode::Hybrid => &self.hybrid,
        }
    }
}

/// What the box shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HybridSearchBoxProps {
    /// The results, each with both raw scores.
    pub results: Vec<HybridResult>,
    /// Type filters.
    pub filters: Vec<HybridFilter>,
    /// Fused scores under it are hidden.
    pub threshold: f64,
    /// The request's state.
    pub status: HybridStatus,
    /// What failed.
    pub error: Option<String>,
    /// The index is building: nothing takes input.
    pub disabled: bool,
    /// Every string.
    pub labels: HybridSearchBoxLabels,
    /// The results list grows to this height, then scrolls.
    pub max_height: f32,
}

impl Default for HybridSearchBoxProps {
    fn default() -> Self {
        Self {
            results: Vec::new(),
            filters: Vec::new(),
            threshold: 0.2,
            status: HybridStatus::Idle,
            error: None,
            disabled: false,
            labels: HybridSearchBoxLabels::default(),
            max_height: 560.0,
        }
    }
}

impl HybridSearchBoxProps {
    setters!(
        results: Vec<HybridResult>, filters: Vec<HybridFilter>, threshold: f64, status: HybridStatus,
        error: Option<String>, disabled: bool, labels: HybridSearchBoxLabels, max_height: f32,
    );
}

/// A result in rank order, with its fused score and the shares behind it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HybridRanked {
    /// The result.
    pub result: HybridResult,
    /// 1-based rank.
    pub rank: usize,
    /// The fused score.
    pub score: f64,
    /// The keyword part of it.
    pub keyword_share: f64,
    /// The semantic part of it.
    pub semantic_share: f64,
}

// Scores are clamped finite numbers (see `unit`), so equality is total.
impl Eq for HybridRanked {}

fn unit(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// The shares of a result's fused score in `mode` at semantic `weight`: (keyword part, semantic part).
#[must_use]
pub fn hybrid_shares(r: &HybridResult, mode: HybridMode, weight: f64) -> (f64, f64) {
    let w = unit(weight);
    match mode {
        HybridMode::Keyword => (unit(r.keyword), 0.0),
        HybridMode::Semantic => (0.0, unit(r.semantic)),
        HybridMode::Hybrid => ((1.0 - w) * unit(r.keyword), w * unit(r.semantic)),
    }
}

/// The results that pass `filters` (none active passes all) and `threshold`, best fused score first; equal scores
/// keep the given order.
#[must_use]
pub fn hybrid_rank(
    results: &[HybridResult],
    mode: HybridMode,
    weight: f64,
    filters: &[String],
    threshold: f64,
) -> Vec<HybridRanked> {
    let mut out: Vec<HybridRanked> = results
        .iter()
        .filter(|r| filters.is_empty() || r.kind.as_ref().is_some_and(|k| filters.contains(k)))
        .filter_map(|r| {
            let (k, s) = hybrid_shares(r, mode, weight);
            let score = k + s;
            (score > 0.0 && score >= threshold).then(|| HybridRanked {
                result: r.clone(),
                rank: 0,
                score,
                keyword_share: k,
                semantic_share: s,
            })
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    for (i, r) in out.iter_mut().enumerate() {
        r.rank = i.saturating_add(1);
    }
    out
}

/// A search box; see [`hybrid_search_box`].
#[must_use]
pub struct HybridSearchBox {
    props: Value<HybridSearchBoxProps>,
    query: Bind<String>,
    mode: Bind<HybridMode>,
    weight: Bind<f64>,
    active: Bind<Vec<String>>,
    on_submit: Option<Callback<(String, HybridMode, f64)>>,
    on_select: Option<Callback<String>>,
    on_retry: Option<Callback<()>>,
}

/// Search with keyword, semantic and hybrid modes over results that carry both scores.
pub fn hybrid_search_box<M>(props: impl IntoValue<HybridSearchBoxProps, M>) -> HybridSearchBox {
    HybridSearchBox {
        props: props.into_value(),
        query: Bind::default_value(String::new()),
        mode: Bind::default_value(HybridMode::Hybrid),
        weight: Bind::default_value(0.6),
        active: Bind::default_value(Vec::new()),
        on_submit: None,
        on_select: None,
        on_retry: None,
    }
}

impl HybridSearchBox {
    /// Bind the query.
    pub fn query(mut self, model: impl Into<Model<String>>) -> Self {
        self.query = self.query.with_model(model);
        self
    }
    /// The query at mount, kept by the box.
    pub fn default_query(mut self, q: impl Into<String>) -> Self {
        self.query = self.query.with_default(q.into());
        self
    }
    /// Hear query changes.
    pub fn on_query_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.query = self.query.on_change(f);
        self
    }
    /// Bind the mode.
    pub fn mode(mut self, model: impl Into<Model<HybridMode>>) -> Self {
        self.mode = self.mode.with_model(model);
        self
    }
    /// The mode at mount, kept by the box.
    pub fn default_mode(mut self, m: HybridMode) -> Self {
        self.mode = self.mode.with_default(m);
        self
    }
    /// Hear mode changes.
    pub fn on_mode_change(mut self, f: impl Fn(HybridMode) + 'static) -> Self {
        self.mode = self.mode.on_change(f);
        self
    }
    /// Bind the semantic weight, 0 to 1.
    pub fn weight(mut self, model: impl Into<Model<f64>>) -> Self {
        self.weight = self.weight.with_model(model);
        self
    }
    /// The weight at mount, kept by the box.
    pub fn default_weight(mut self, w: f64) -> Self {
        self.weight = self.weight.with_default(w);
        self
    }
    /// Hear weight changes.
    pub fn on_weight_change(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.weight = self.weight.on_change(f);
        self
    }
    /// Bind the active filter ids.
    pub fn active_filters(mut self, model: impl Into<Model<Vec<String>>>) -> Self {
        self.active = self.active.with_model(model);
        self
    }
    /// Hear active filter changes.
    pub fn on_active_filters_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.active = self.active.on_change(f);
        self
    }
    /// Run a search: Enter in the field.
    pub fn on_submit(mut self, f: impl Fn(String, HybridMode, f64) + 'static) -> Self {
        self.on_submit = Some(Callback::new(move |(q, m, w)| f(q, m, w)));
        self
    }
    /// A result was opened.
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }
    /// Retry a failed search.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<HybridSearchBoxProps>,
    mode: UseModel<HybridMode>,
    weight: UseModel<f64>,
    active: UseModel<Vec<String>>,
    terms: Computed<Vec<String>>,
}

impl Cx {
    fn mode(self) -> HybridMode {
        self.mode.get().unwrap_or_default()
    }
    fn off(self) -> bool {
        self.data.with(|p| p.disabled)
    }
    /// The active filters that the props still offer: a filter the props drop stops filtering.
    fn filters(self) -> Vec<String> {
        let on = self.active.get().unwrap_or_default();
        self.data.with(|p| {
            on.into_iter()
                .filter(|id| p.filters.iter().any(|f| f.id == *id))
                .collect()
        })
    }
}

impl IntoElement for HybridSearchBox {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            let query = once::use_model(self.query.clone());
            let mode = once::use_model(self.mode.clone());
            let weight = once::use_model(self.weight.clone());
            let active = once::use_model(self.active.clone());
            let terms = Computed::new(move || query_terms(&query.get().unwrap_or_default()));
            let cx = Cx {
                c,
                data,
                mode,
                weight,
                active,
                terms,
            };
            let ranked = Computed::new(move || {
                let filters = cx.filters();
                let (m, w) = (cx.mode(), weight.get().unwrap_or(0.6));
                data.with(|p| hybrid_rank(&p.results, m, w, &filters, p.threshold))
            });
            div()
                .named("hybrid-search-box")
                .role(Role::Search)
                .aria_label(move || Some(data.with(|p| p.labels.search.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .width(pct(100.0))
                .child(field_card(cx, query, self.on_submit))
                .child(filter_row(cx))
                .child(status_line(cx, ranked, self.on_retry))
                .child(results(cx, ranked, self.on_select))
                .into_element()
        })
        .into_element()
    }
}

fn field_card(cx: Cx, query: UseModel<String>, submit: Option<Callback<(String, HybridMode, f64)>>) -> Div {
    let Cx { c, data, mode, .. } = cx;
    let field = TextField::new(query.get_untracked().unwrap_or_default());
    let _sync_out = gui::watch(move || field.text(), move |t, _| query.set(t.clone()));
    let _sync_in = gui::watch(
        move || query.get(),
        move |t, _| {
            if let Some(t) = t
                && field.edit.with_untracked(|e| e.text() != *t)
            {
                field.set_text(t.clone());
            }
        },
    );
    let keys = move |ev: &KeyEvent| {
        if field.edit.with_untracked(|e| e.preedit().is_some()) {
            return false;
        }
        if ev.is(NamedKey::Enter) {
            if let Some(submit) = &submit {
                let q = field.edit.with_untracked(|e| e.text().to_owned());
                let _called = submit.call((
                    q,
                    mode.get_untracked().unwrap_or_default(),
                    cx.weight.get_untracked().unwrap_or(0.6),
                ));
            }
            return true;
        }
        if ev.is(NamedKey::Escape) && field.edit.with_untracked(|e| !e.text().is_empty()) {
            field.set_text(String::new());
            return true;
        }
        false
    };
    div()
        .named("hybrid-search-field")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .opacity(move || if cx.off() { 0.6 } else { 1.0 })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(14.0)
                .height(48.0)
                .icon_size(16.0)
                .child(
                    icon(Icon::Search)
                        .aria_hidden(true)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    input()
                        .named("hybrid-search-input")
                        .field(field)
                        .disabled(move || cx.off())
                        .placeholder(move || data.with(|p| p.labels.placeholder.clone()))
                        .flex_grow(1.0)
                        .border(0.0)
                        .background(None)
                        .text_size(15.0)
                        .map(move |t| {
                            let keys = keys.clone();
                            t.aria_label(move || Some(data.with(|p| p.labels.search.clone())))
                                .on_key_down(move |ev: &KeyEvent| keys(ev))
                        }),
                )
                .child(show(
                    move || query.with(|q| !q.is_empty()).unwrap_or_default(),
                    move || {
                        let i = Interaction::new();
                        div()
                            .named("hybrid-search-clear")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .aria_label(move || Some(data.with(|p| p.labels.clear.clone())))
                            .size(24.0)
                            .hit_slop(10.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .radius(move || c.get().radius.sm)
                            .icon_size(14.0)
                            .cursor(Cursor::Pointer)
                            .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| field.set_text(String::new()))
                            .child(icon(Icon::CircleX).aria_hidden(true))
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .gap(12.0)
                .padding(8.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(mode_group(cx))
                .child(show(move || cx.mode() == HybridMode::Hybrid, move || weight_row(cx))),
        )
}

fn mode_group(cx: Cx) -> Div {
    let Cx { c, data, mode, .. } = cx;
    let picked = Signal::new(Some(mode.get_untracked().unwrap_or_default().id().to_owned()));
    let _from_model = gui::watch(
        move || mode.get(),
        move |m, _| picked.set(Some(m.unwrap_or_default().id().to_owned())),
    );
    let _to_model = gui::watch(
        move || picked.get(),
        move |p, _| match p.as_deref().and_then(HybridMode::of) {
            Some(m) => mode.set(m),
            // A toggle group lets its pressed item go; a mode is always picked.
            None => picked.set(Some(mode.get_untracked().unwrap_or_default().id().to_owned())),
        },
    );
    div()
        .named("hybrid-search-modes")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| p.labels.modes.clone())))
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .child(
            toggle_group()
                .model(picked)
                .disabled(move || cx.off())
                .size(shadcn::ToggleSize::Sm)
                .children(HybridMode::ALL.map(|m| {
                    toggle_group_item(m.id()).child(
                        text_bound(move || data.with(|p| p.labels.mode(m).to_owned()))
                            .named("hybrid-search-mode")
                            .text_size(13.0),
                    )
                })),
        )
}

fn weight_row(cx: Cx) -> Div {
    let Cx { c, data, weight, .. } = cx;
    let percent = move |w: f64| super::search_parts::round(unit(w) * 100.0);
    let positions = Signal::new(vec![f64::from(
        i32::try_from(percent(weight.get_untracked().unwrap_or(0.6))).unwrap_or(60),
    )]);
    let _from_model = gui::watch(
        move || weight.get(),
        move |w, _| {
            let p = f64::from(i32::try_from(percent(w.unwrap_or(0.6))).unwrap_or(60));
            if positions.with_untracked(|v| v.first().copied()) != Some(p) {
                positions.set(vec![p]);
            }
        },
    );
    let _to_model = gui::watch(
        move || positions.get(),
        move |v, _| {
            if let Some(p) = v.first() {
                weight.set(p / 100.0);
            }
        },
    );
    let end = move |dot: fn(&ChatcnTokens) -> gui::Color, label: fn(&HybridSearchBoxLabels) -> String| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .flex_shrink(0.0)
            .child(div().size(6.0).radius(3.0).background(move || Some(dot(&c.get()))))
            .child(
                text_bound(move || data.with(|p| label(&p.labels)))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            )
    };
    div()
        .named("hybrid-search-weight")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .flex_grow(1.0)
        .min_width(240.0)
        .child(end(|t| t.fg_subtle, |l| l.exact_words.clone()))
        .child(
            div().flex_grow(1.0).child(
                slider(Orientation::Horizontal)
                    .named("hybrid-search-slider")
                    .model(positions)
                    .min(0.0)
                    .max(100.0)
                    .step(5.0)
                    .disabled(move || cx.off()),
            ),
        )
        .child(end(|t| t.fg, |l| l.meaning.clone()))
        .child(
            text_bound(move || format!("{}%", percent(weight.get().unwrap_or(0.6))))
                .named("hybrid-search-weight-value")
                .text_size(12.0)
                .font_weight(600)
                .tabular_nums(true),
        )
}

fn filter_row(cx: Cx) -> impl IntoElement {
    let Cx { c, data, active, .. } = cx;
    show(
        move || data.with(|p| !p.filters.is_empty()),
        move || {
            div()
                .named("hybrid-search-filters")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.labels.filters.clone())))
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(6.0)
                .child(each(
                    move || data.with(|p| p.filters.clone()),
                    |f| f.id.clone(),
                    move |row| {
                        let i = Interaction::new();
                        let id = row.key();
                        let id2 = id.clone();
                        let on = Computed::new(move || active.with(|a| a.contains(&id2)).unwrap_or_default());
                        div()
                            .named("hybrid-search-filter")
                            .interaction(i)
                            .role(Role::Button)
                            .aria_label(move || Some(row.with_item(|f| f.label.clone())))
                            .focusable()
                            .disabled(move || cx.off())
                            .aria_pressed(move || {
                                Some(if on.get() {
                                    gui::Toggled::True
                                } else {
                                    gui::Toggled::False
                                })
                            })
                            .padding_x(12.0)
                            .height(30.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .radius(15.0)
                            .border(1.0)
                            .border_color(move || if on.get() { c.get().fg } else { c.get().border })
                            .background(move || {
                                if on.get() {
                                    Some(c.get().fill_active)
                                } else {
                                    i.hovered().then(|| c.get().fill_hover)
                                }
                            })
                            .cursor(Cursor::Pointer)
                            .transition(Properties::COLORS)
                            .duration_ms(crate::motion::FAST * 1000.0)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                let id = id.clone();
                                active.update(move |a| {
                                    if let Some(at) = a.iter().position(|x| *x == id) {
                                        a.remove(at);
                                    } else {
                                        a.push(id);
                                    }
                                });
                            })
                            .child(
                                text_bound(move || row.with_item(|f| f.label.clone()))
                                    .text_size(13.0)
                                    .font_weight(500),
                            )
                    },
                ))
        },
    )
}

/// The mode most likely to find something when `mode` finds nothing: the other mode with the most results.
fn better_mode(p: &HybridSearchBoxProps, mode: HybridMode, weight: f64, filters: &[String]) -> Option<HybridMode> {
    HybridMode::ALL
        .into_iter()
        .filter(|m| *m != mode)
        .map(|m| (m, hybrid_rank(&p.results, m, weight, filters, p.threshold).len()))
        .filter(|(_, n)| *n > 0)
        // On a tie the single other mode wins over hybrid (the last equal maximum is kept, so walk backwards).
        .rev()
        .max_by_key(|(_, n)| *n)
        .map(|(m, _)| m)
}

fn status_line(cx: Cx, ranked: Computed<Vec<HybridRanked>>, retry: Option<Callback<()>>) -> Div {
    let Cx { c, data, mode, .. } = cx;
    let can_retry = retry.is_some();
    let offer = Computed::new(move || {
        if !ranked.with(Vec::is_empty) || data.with(|p| p.status != HybridStatus::Idle || p.results.is_empty()) {
            return None;
        }
        let filters = cx.filters();
        let w = cx.weight.get().unwrap_or(0.6);
        data.with(|p| better_mode(p, cx.mode(), w, &filters))
    });
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_wrap(true)
        .gap(8.0)
        .padding_x(4.0)
        .child(
            text_bound(move || {
                let n = ranked.with(Vec::len);
                data.with(|p| {
                    if p.disabled {
                        p.labels.building.clone()
                    } else if p.status == HybridStatus::Error {
                        p.error.clone().unwrap_or_default()
                    } else if p.status == HybridStatus::Loading {
                        format!("{}…", p.labels.searching)
                    } else if n == 0 && !p.results.is_empty() {
                        match cx.mode() {
                            HybridMode::Keyword => p.labels.no_keyword.clone(),
                            HybridMode::Semantic => p.labels.no_semantic.clone(),
                            HybridMode::Hybrid => p.labels.no_hybrid.clone(),
                        }
                    } else {
                        format!("{n} {}", if n == 1 { &p.labels.result } else { &p.labels.results })
                    }
                })
            })
            .named("hybrid-search-status")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .text_size(12.0)
            .text_color(move || {
                if data.with(|p| p.status == HybridStatus::Error && !p.disabled) {
                    c.get().status.red.fg
                } else {
                    c.get().fg_subtle
                }
            }),
        )
        .child(show(
            move || can_retry && data.with(|p| p.status == HybridStatus::Error && !p.disabled),
            move || {
                let retry = retry.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("hybrid-search-retry")
                    .child(text_bound(move || data.with(|p| p.labels.retry.clone())))
                    .on_click(move |_| {
                        if let Some(retry) = &retry {
                            let _called = retry.call(());
                        }
                    })
            },
        ))
        .child(show(
            move || offer.with(Option::is_some),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("hybrid-search-try")
                    .child(text_bound(move || {
                        let m = offer.get().unwrap_or_default();
                        data.with(|p| format!("{} {}", p.labels.try_mode, p.labels.mode(m).to_lowercase()))
                    }))
                    .on_click(move |_| {
                        if let Some(m) = offer.get_untracked() {
                            mode.set(m);
                        }
                    })
            },
        ))
}

/// `text` as spans: the query's terms underlined in full ink (so a match survives grayscale), the rest in `base`.
fn marked(t: &ChatcnTokens, text: &str, terms: &[String], base: gui::Color, mark: bool) -> Vec<Span> {
    if !mark {
        return vec![span(text.to_owned()).text_color(base)];
    }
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

/// Why a result ranked, in words.
fn why(r: &HybridRanked, mode: HybridMode, weight: f64, terms: &[String], l: &HybridSearchBoxLabels) -> String {
    match mode {
        HybridMode::Keyword => {
            let hay = format!("{} {}", r.result.title, r.result.snippet);
            let hits: Vec<String> = terms
                .iter()
                .filter(|t| {
                    highlight_chunk_terms(&hay, std::slice::from_ref(t))
                        .iter()
                        .any(|(_, h)| *h)
                })
                .cloned()
                .collect();
            if hits.is_empty() {
                format!("{:.2} {}", r.keyword_share, l.keyword.to_lowercase())
            } else {
                format!("Matches {}", hits.join(", "))
            }
        }
        HybridMode::Semantic => format!("{:.2} similarity", r.semantic_share),
        HybridMode::Hybrid => format!(
            "{:.2} {} + {:.2} {} at {}%",
            r.keyword_share,
            l.keyword.to_lowercase(),
            r.semantic_share,
            l.semantic.to_lowercase(),
            super::search_parts::round(unit(weight) * 100.0)
        ),
    }
}

/// A windowed result row's item: the ranked result at the row's index, read in bindings.
#[derive(Clone, Copy)]
struct Item(Computed<Option<HybridRanked>>);

impl Item {
    fn with_item<R: Default>(self, f: impl FnOnce(&HybridRanked) -> R) -> R {
        self.0.with(|r| r.as_ref().map(f).unwrap_or_default())
    }
    fn key(self) -> String {
        gui::untrack(|| self.with_item(|r| r.result.id.clone()))
    }
}

/// A result row's height before it is measured.
const RESULT_ROW: f32 = 100.0;

fn results(cx: Cx, ranked: Computed<Vec<HybridRanked>>, select: Option<Callback<String>>) -> Div {
    let Cx { c, data, terms, .. } = cx;
    // Windowed: thousands of results build only the rows in view, up to `max_height` tall.
    let list = ListState::new(RESULT_ROW);
    list.fit_rows(Some(data.with_untracked(|p| p.max_height)));
    let _fit = gui::watch(move || data.with(|p| p.max_height), move |h, _| list.fit_rows(Some(*h)));
    div()
        .named("hybrid-search-results")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .opacity(move || {
            if data.with(|p| p.status == HybridStatus::Loading) {
                0.5
            } else {
                1.0
            }
        })
        .child(virtual_each(
            &list,
            move || u64::try_from(ranked.with(Vec::len)).unwrap_or(0),
            move |i| {
                ranked.with(|v| {
                    v.get(usize::try_from(i).unwrap_or(usize::MAX))
                        .map_or(i, |r| gui::key_of(&r.result.id))
                })
            },
            move |r: ListRow| {
                let row = Item(Computed::new(move || {
                    let i = usize::try_from(r.index()).unwrap_or(usize::MAX);
                    ranked.with(|v| v.get(i).cloned())
                }));
                let select = select.clone();
                let i = Interaction::new();
                let mark = move || cx.mode() != HybridMode::Semantic;
                let bar = move |share: fn(&HybridRanked) -> f64| {
                    move || px(crate::data::parts::px32(row.with_item(share) * 56.0))
                };
                div()
                    .named("hybrid-search-result")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(move || {
                        Some(row.with_item(|r| format!("{}. {}, score {:.2}", r.rank, r.result.title, r.score)))
                    })
                    .display(Display::Flex)
                    .gap(12.0)
                    .padding_y(12.0)
                    .padding_x(4.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .background(move || i.hovered().then(|| c.get().fill_hover))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        if let Some(select) = &select {
                            let _called = select.call(row.key());
                        }
                    })
                    .child(
                        text_bound(move || row.with_item(|r| r.rank.to_string()))
                            .width(16.0)
                            .flex_shrink(0.0)
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(12.0)
                                    .child(
                                        text_spans(move || {
                                            let t = c.get();
                                            terms.with(|terms| {
                                                row.with_item(|r| marked(&t, &r.result.title, terms, t.fg, mark()))
                                            })
                                        })
                                        .flex_grow(1.0)
                                        .text_size(14.0)
                                        .font_weight(600),
                                    )
                                    .child(
                                        div()
                                            .named("hybrid-search-bar")
                                            .aria_hidden(true)
                                            .display(Display::Flex)
                                            .width(56.0)
                                            .height(4.0)
                                            .flex_shrink(0.0)
                                            .radius(2.0)
                                            .background(move || Some(c.get().fill_active))
                                            .child(
                                                div()
                                                    .height(4.0)
                                                    .width(bar(|r| r.keyword_share))
                                                    .background(move || Some(c.get().fg_subtle))
                                                    .transition(Properties::WIDTH)
                                                    .duration_ms(crate::motion::FAST * 1000.0),
                                            )
                                            .child(
                                                div()
                                                    .height(4.0)
                                                    .width(bar(|r| r.semantic_share))
                                                    .background(move || Some(c.get().fg))
                                                    .transition(Properties::WIDTH)
                                                    .duration_ms(crate::motion::FAST * 1000.0),
                                            ),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(|r| format!("{:.2}", r.score)))
                                            .named("hybrid-search-score")
                                            .width(32.0)
                                            .text_align(TextAlign::Right)
                                            .text_size(13.0)
                                            .font_weight(600)
                                            .tabular_nums(true),
                                    ),
                            )
                            .child(
                                text_spans(move || {
                                    let t = c.get();
                                    terms.with(|terms| {
                                        row.with_item(|r| marked(&t, &r.result.snippet, terms, t.fg_muted, mark()))
                                    })
                                })
                                .text_size(13.0)
                                .line_height(20.0),
                            )
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_wrap(true)
                                    .gap(12.0)
                                    .child(
                                        text_bound(move || {
                                            row.with_item(|r| r.result.source.clone().unwrap_or_default())
                                        })
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle),
                                    )
                                    .child(
                                        text_bound(move || {
                                            let (m, w) = (cx.mode(), cx.weight.get().unwrap_or(0.6));
                                            terms.with(|terms| {
                                                data.with(|p| row.with_item(|r| why(r, m, w, terms, &p.labels)))
                                            })
                                        })
                                        .named("hybrid-search-why")
                                        .text_size(12.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle),
                                    ),
                            ),
                    )
            },
        ))
}
