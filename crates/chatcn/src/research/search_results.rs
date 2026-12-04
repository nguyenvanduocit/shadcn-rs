//! Search results: what a search tool found, as a full list (site, title, snippet with the query's words set
//! heavier, date), a compact list, or an image grid; the query and the result count on top.
//!
//! The results are a labelled region of links; a whole row is the hit area and its title the accessible name. The
//! view switcher is a radio group with roving focus, after the results in Tab order. The count is a polite live
//! region: "Searching", then the number of results once. Loading shows static skeletons in the shape of the view;
//! a failed search says "Search failed" beside a red icon, never colour alone. Hover changes colours over 150 ms;
//! images fade in over 200 ms; switching views is instant.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, Icon, ImageSource, Model, NamedKey, Role, Span, Toggled, Track, div, icon, image,
    span, text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::domain_of;
use crate::motion;
use crate::research::glyphs;
use crate::research::parts::{Latest, Pic, initial, letter_tile, word_hits};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// A calendar date, shown in the results' locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SearchDate {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month.
    pub day: u8,
}

impl SearchDate {
    /// `year`-`month`-`day`.
    #[must_use]
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// The date as `locale` writes it short: `Jun 14, 2022` in `en-US`, `14 Jun 2022` elsewhere.
    #[must_use]
    pub fn format(self, locale: &str) -> String {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let month = MONTHS
            .get(usize::from(self.month.saturating_sub(1)))
            .copied()
            .unwrap_or("?");
        if locale.eq_ignore_ascii_case("en-US") || locale.is_empty() {
            format!("{month} {}, {}", self.day, self.year)
        } else {
            format!("{} {month} {}", self.day, self.year)
        }
    }
}

/// A count as `locale` groups it: `2,140` in `en-US`, `2.140` in `de-DE`, `2 140` in `fr-FR`.
#[must_use]
pub fn format_search_count(n: u64, locale: &str) -> String {
    let lang = locale.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase();
    let sep = match lang.as_str() {
        "de" | "es" | "it" | "nl" | "pt" | "id" | "da" | "tr" => '.',
        "fr" | "ru" | "sv" | "nb" | "fi" | "pl" | "cs" | "uk" => '\u{202f}',
        _ => ',',
    };
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len().saturating_mul(2));
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// One result.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SearchResult {
    /// Its address: the key that tells results apart.
    pub url: String,
    /// Its title.
    pub title: String,
    /// A passage from it.
    pub snippet: Option<String>,
    /// The site's name ("Baymard Institute").
    pub site: Option<String>,
    /// The domain shown; taken from `url` when `None`.
    pub domain: Option<String>,
    /// The site's icon, in place of the letter tile.
    pub favicon: Option<ImageSource>,
    /// When it was published.
    pub date: Option<SearchDate>,
    /// Its picture, for the image grid. `None` keeps the frame (a picture still loading or broken).
    pub image: Option<ImageSource>,
}

// Pictures compare by their shared pixels, so equality is total.
impl Eq for SearchResult {}

impl SearchResult {
    setters!(
        url: String,
        title: String,
        snippet: Option<String>,
        site: Option<String>,
        domain: Option<String>,
        favicon: Option<ImageSource>,
        date: Option<SearchDate>,
        image: Option<ImageSource>,
    );

    /// The result `title` at `url`.
    #[must_use]
    pub fn new(url: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    /// The domain shown.
    #[must_use]
    pub fn shown_domain(&self) -> String {
        self.domain.clone().unwrap_or_else(|| domain_of(&self.url))
    }

    /// The address as a trail: `baymard.com › blog › line-length-readability`.
    #[must_use]
    pub fn trail(&self) -> String {
        let rest = self.url.split_once("://").map_or(self.url.as_str(), |(_, r)| r);
        let path = rest.split(['?', '#']).next().unwrap_or(rest);
        let mut parts = vec![self.shown_domain()];
        parts.extend(path.split('/').skip(1).filter(|s| !s.is_empty()).map(str::to_owned));
        parts.join(" \u{203a} ")
    }
}

/// A full list, a compact list or an image grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SearchResultsVariant {
    /// Site, title, date and snippet.
    #[default]
    List,
    /// One line per result.
    Compact,
    /// A grid of 4:3 pictures.
    Images,
}

impl SearchResultsVariant {
    /// Every view.
    pub const ALL: [Self; 3] = [Self::List, Self::Compact, Self::Images];

    /// Its name for the switcher.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::List => "List view",
            Self::Compact => "Compact view",
            Self::Images => "Image view",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::List => glyphs::list(),
            Self::Compact => glyphs::rows(),
            Self::Images => glyphs::grid(),
        }
    }
}

/// What search results show.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SearchResultsProps {
    /// The results.
    pub results: Vec<SearchResult>,
    /// The query: in the header, and its words heavier in snippets.
    pub query: String,
    /// Total matches from the search; the number of results when `None`.
    pub total: Option<u64>,
    /// How long the search took.
    pub duration: Option<Duration>,
    /// The views the switcher offers.
    pub variants: Vec<SearchResultsVariant>,
    /// Skeletons in the shape of the view.
    pub loading: bool,
    /// What went wrong, for the error state.
    pub error: Option<String>,
    /// Set the query's words heavier in snippets. On by default.
    pub highlight: bool,
    /// What zero results say; "No results for “query”" by default.
    pub empty: Option<String>,
    /// The locale for dates and counts: `en-US` by default, so every run agrees.
    pub locale: String,
    /// Retry, for the error state.
    pub on_retry: Option<Callback<()>>,
    /// A result opened: it and its index.
    pub on_result_click: Option<Callback<(SearchResult, usize)>>,
}

impl Default for SearchResultsProps {
    fn default() -> Self {
        Self {
            results: Vec::new(),
            query: String::new(),
            total: None,
            duration: None,
            variants: SearchResultsVariant::ALL.to_vec(),
            loading: false,
            error: None,
            highlight: true,
            empty: None,
            locale: "en-US".to_owned(),
            on_retry: None,
            on_result_click: None,
        }
    }
}

impl SearchResultsProps {
    setters!(
        results: Vec<SearchResult>,
        query: String,
        total: Option<u64>,
        duration: Option<Duration>,
        variants: Vec<SearchResultsVariant>,
        loading: bool,
        error: Option<String>,
        highlight: bool,
        empty: Option<String>,
        locale: String,
    );

    /// `results` for `query`.
    #[must_use]
    pub fn new(query: impl Into<String>, results: Vec<SearchResult>) -> Self {
        Self {
            query: query.into(),
            results,
            ..Self::default()
        }
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_result_click`](Self::on_result_click): `f(result, index)`.
    #[must_use]
    pub fn on_result_click(mut self, f: impl Fn(SearchResult, usize) + 'static) -> Self {
        self.on_result_click = Some(Callback::new(move |(r, i)| f(r, i)));
        self
    }

    /// "2,140 results in 0.42 s".
    #[must_use]
    pub fn count_words(&self) -> String {
        let n = self
            .total
            .unwrap_or_else(|| u64::try_from(self.results.len()).unwrap_or(u64::MAX));
        let noun = if n == 1 { "result" } else { "results" };
        let count = format_search_count(n, &self.locale);
        match self.duration {
            Some(d) => format!("{count} {noun} in {:.2} s", d.as_secs_f64()),
            None => format!("{count} {noun}"),
        }
    }
}

/// Search results being built: the view is the caller's (`variant`) or their own (`default_variant`); a switcher
/// shows once the caller follows the view (`variant` or `on_variant_change`).
#[must_use]
pub struct SearchResults {
    props: Value<SearchResultsProps>,
    variant: Bind<SearchResultsVariant>,
    switcher: bool,
}

/// Search results showing `props` (a value or a closure).
pub fn search_results<M>(props: impl IntoValue<SearchResultsProps, M>) -> SearchResults {
    SearchResults {
        props: props.into_value(),
        variant: Bind::default(),
        switcher: false,
    }
}

impl SearchResults {
    /// The view is the caller's, both ways; the switcher shows.
    pub fn variant(mut self, variant: impl Into<Model<SearchResultsVariant>>) -> Self {
        self.variant = self.variant.with_model(variant);
        self.switcher = true;
        self
    }

    /// The view to start in, kept by the results.
    pub fn default_variant(mut self, variant: SearchResultsVariant) -> Self {
        self.variant = self.variant.with_default(variant);
        self
    }

    /// Hears each change of view; the switcher shows.
    pub fn on_variant_change(mut self, f: impl Into<Callback<SearchResultsVariant>>) -> Self {
        self.variant = self.variant.on_change(f);
        self.switcher = true;
        self
    }
}

/// What the body shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    Loading(SearchResultsVariant),
    Failed,
    Empty,
    Results,
}

impl IntoElement for SearchResults {
    fn into_element(self) -> Element {
        let Self {
            props,
            variant,
            switcher,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = gui::Computed::new(move || crate::read(&props));
            let view = once::use_model(variant);
            let shown = move || view.get().unwrap_or_default();
            // A plain read of `data`, not a deduped Computed: the branch it keys holds the result list, which must
            // see every change of `data` (issue 310, GUI-SHOW-DEDUP).
            let body = move || {
                data.with(|p| {
                    if p.loading {
                        Body::Loading(shown())
                    } else if p.error.is_some() {
                        Body::Failed
                    } else if p.results.is_empty() {
                        Body::Empty
                    } else {
                        Body::Results
                    }
                })
            };
            let open = move |at: usize| {
                let hit = latest.now(|p| {
                    let r = p.results.get(at).cloned()?;
                    Some((r, p.on_result_click.clone()?))
                });
                if let Some((r, f)) = hit {
                    let _ = f.call((r, at));
                }
            };
            let header = div()
                .named("search-results-header")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .min_height(32.0)
                .padding_right(if switcher { 72.0 } else { 0.0 })
                .text_size(13.0)
                .child(
                    text_spans(move || {
                        let t = c.get();
                        data.with(|p| {
                            vec![
                                span("Results for ").text_color(t.fg_muted),
                                span(p.query.clone()).text_color(t.fg).font_weight(500),
                            ]
                        })
                    })
                    .named("search-results-query")
                    .min_width(0.0)
                    .line_clamp(1),
                )
                .child(
                    text_bound(move || match body() {
                        Body::Loading(_) => "Searching\u{2026}".to_owned(),
                        Body::Failed => String::new(),
                        Body::Empty | Body::Results => data.with(SearchResultsProps::count_words),
                    })
                    .named("search-results-count")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .flex_shrink(0.0)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
                );
            let content = div()
                .named("search-results-body")
                .child(dynamic_view(body, move |b: &Body| match *b {
                    Body::Loading(v) => skeleton(c, v).into_element(),
                    Body::Failed => failed(c, data, latest).into_element(),
                    Body::Empty => text_bound(move || {
                        data.with(|p| {
                            p.empty
                                .clone()
                                .unwrap_or_else(|| format!("No results for \u{201c}{}\u{201d}", p.query))
                        })
                    })
                    .named("search-results-empty")
                    .padding_y(24.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .into_element(),
                    Body::Results => dynamic_view(shown, move |v: &SearchResultsVariant| match v {
                        SearchResultsVariant::List => list(c, data, open, false).into_element(),
                        SearchResultsVariant::Compact => list(c, data, open, true).into_element(),
                        SearchResultsVariant::Images => grid(c, data, open).into_element(),
                    })
                    .into_element(),
                }));
            let root = div()
                .named("search-results")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| format!("Results for {}", p.query))))
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .text_color(move || c.get().fg)
                .child(header)
                .child(content);
            if switcher {
                root.child(switch(c, data, view)).into_element()
            } else {
                root.into_element()
            }
        })
        .into_element()
    }
}

/// The view switcher: a radio group with one Tab stop; the arrows move and choose.
fn switch(c: ChatcnHandle, data: gui::Computed<SearchResultsProps>, view: once::UseModel<SearchResultsVariant>) -> Div {
    let offered = move || data.with(|p| p.variants.clone());
    let handles = SearchResultsVariant::ALL.map(|_| gui::FocusHandle::new());
    // An arrow chooses the next offered view and moves focus to it, as a radio group does.
    let pick = move |step: isize| {
        let now = view.get_untracked().unwrap_or_default();
        let all = gui::untrack(offered);
        let at = all.iter().position(|v| *v == now).unwrap_or(0);
        let len = isize::try_from(all.len().max(1)).unwrap_or(1);
        let next = isize::try_from(at).unwrap_or(0).saturating_add(step).rem_euclid(len);
        if let Some(v) = all.get(next.unsigned_abs()) {
            view.set(*v);
            let slot = SearchResultsVariant::ALL.iter().position(|x| x == v);
            if let Some(h) = slot.and_then(|s| handles.get(s)) {
                h.focus();
            }
        }
    };
    let buttons = SearchResultsVariant::ALL.map(|v| {
        let i = gui::Interaction::new();
        let slot = SearchResultsVariant::ALL.iter().position(|x| *x == v).unwrap_or(0);
        let focus = handles.get(slot).copied().unwrap_or_default();
        let on = move || view.get().unwrap_or_default() == v;
        div()
            .named("search-results-view")
            .role(Role::RadioButton)
            .aria_label(Some(v.label().to_owned()))
            .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
            .track_focus(focus)
            .tab_stop(on)
            .interaction(i)
            .display(move || {
                if offered().contains(&v) {
                    Display::Flex
                } else {
                    Display::None
                }
            })
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .size(28.0)
            .radius(move || c.get().radius.sm)
            .icon_size(14.0)
            .cursor(Cursor::Pointer)
            .background(move || on().then(|| c.get().bg))
            .shadow(move || {
                if on() {
                    c.shadcn().shadow(shadcn::theme::ShadowStep::Xs)
                } else {
                    gui::Shadows::new()
                }
            })
            .text_color(move || {
                if on() || i.hovered() {
                    c.get().fg
                } else {
                    c.get().fg_subtle
                }
            })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| view.set(v))
            .on_key_down(move |ev| {
                let step = if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowDown) {
                    1
                } else if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowUp) {
                    -1
                } else {
                    return false;
                };
                pick(step);
                true
            })
            .child(icon(v.glyph()))
    });
    div()
        .named("search-results-switcher")
        .role(Role::RadioGroup)
        .aria_label(Some("View".to_owned()))
        .position(Position::Absolute)
        .top(0.0)
        .right(0.0)
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .children(buttons)
}

/// The snippet's spans: the query's words heavier and in full ink, when `highlight`.
fn snippet_spans(t: &ChatcnTokens, p: &SearchResultsProps, snippet: &str) -> Vec<Span> {
    let hits = if p.highlight {
        word_hits(snippet, &p.query)
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    let mut at = 0_usize;
    for (a, b) in hits {
        out.push(span(snippet.get(at..a).unwrap_or_default().to_owned()).text_color(t.fg_muted));
        out.push(
            span(snippet.get(a..b).unwrap_or_default().to_owned())
                .text_color(t.fg)
                .font_weight(600),
        );
        at = b;
    }
    out.push(span(snippet.get(at..).unwrap_or_default().to_owned()).text_color(t.fg_muted));
    out
}

/// The full or compact list: one link per result, keyed by its url.
fn list(
    c: ChatcnHandle,
    data: gui::Computed<SearchResultsProps>,
    open: impl Fn(usize) + Copy + 'static,
    compact: bool,
) -> Div {
    div()
        .named("search-results-list")
        .role(Role::List)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            move || data.with(|p| p.results.clone()),
            |r| r.url.clone(),
            move |row| {
                let i = gui::Interaction::new();
                let first = move || row.index() == 0;
                let link = div()
                    .named("search-result")
                    .role(Role::Link)
                    .focusable()
                    .interaction(i)
                    .aria_label(move || Some(row.with_item(|r| r.title.clone())))
                    .cursor(Cursor::Pointer)
                    .display(Display::Flex)
                    .flex_direction(if compact {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    })
                    .align_items(if compact { Align::Center } else { Align::Stretch })
                    .gap(if compact { 10.0 } else { 6.0 })
                    .padding_y(if compact { 8.0 } else { 12.0 })
                    .padding_x(8.0)
                    .margin_x(-8.0)
                    .radius(move || c.get().radius.md)
                    .background(move || i.hovered().then(|| c.get().fill))
                    .transition(Properties::COLORS)
                    .duration_ms(motion::FAST * 1000.0)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| open(row.index()))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) {
                            open(row.index());
                            true
                        } else {
                            false
                        }
                    });
                let source = div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .min_width(0.0)
                    .text_size(11.0)
                    .child(letter_tile(
                        c,
                        move || row.with_item(|r| initial(&r.shown_domain())),
                        move || row.with_item(|r| r.favicon.clone()),
                    ));
                let title = text_bound(move || row.with_item(|r| r.title.clone()))
                    .named("search-result-title")
                    .aria_hidden(true)
                    .font_weight(500)
                    .text_size(if compact { 13.0 } else { 15.0 })
                    .line_clamp(1)
                    .min_width(0.0)
                    .underline(move || i.hovered())
                    .text_color(move || c.get().fg);
                let row_view = if compact {
                    link.child(source).child(title.flex_shrink(1.0)).child(
                        text_bound(move || row.with_item(SearchResult::shown_domain))
                            .aria_hidden(true)
                            .flex_shrink(0.0)
                            .margin_left(Length::Auto)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                } else {
                    link.child(
                        source
                            .child(
                                text_bound(move || {
                                    row.with_item(|r| r.site.clone().unwrap_or_else(|| r.shown_domain()))
                                })
                                .font_weight(500)
                                .flex_shrink(0.0)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || row.with_item(SearchResult::trail))
                                    .line_clamp(1)
                                    .min_width(0.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(title)
                    .child(show(
                        move || row.with_item(|r| r.snippet.is_some() || r.date.is_some()),
                        move || {
                            text_spans(move || {
                                let t = c.get();
                                data.with(|p| {
                                    row.with_item(|r| {
                                        let mut out = Vec::new();
                                        if let Some(d) = r.date {
                                            out.push(span(d.format(&p.locale)).text_color(t.fg_subtle));
                                            if r.snippet.is_some() {
                                                out.push(span(" \u{b7} ").text_color(t.fg_subtle));
                                            }
                                        }
                                        out.extend(snippet_spans(&t, p, r.snippet.as_deref().unwrap_or_default()));
                                        out
                                    })
                                })
                            })
                            .named("search-result-snippet")
                            .aria_hidden(true)
                            .text_size(13.0)
                            .line_height(LineHeight::Px(20.0))
                        },
                    ))
                };
                div()
                    .role(Role::ListItem)
                    .border_top(move || if first() || compact { 0.0 } else { 1.0 })
                    .border_color(move || c.get().border)
                    .child(row_view)
            },
        ))
}

/// The image grid: three columns of 4:3 frames, the picture fading in once it is there.
fn grid(c: ChatcnHandle, data: gui::Computed<SearchResultsProps>, open: impl Fn(usize) + Copy + 'static) -> Div {
    div()
        .named("search-results-grid")
        .role(Role::List)
        .display(Display::Grid)
        .grid_columns(vec![Track::Fr(1.0), Track::Fr(1.0), Track::Fr(1.0)])
        .gap(12.0)
        .child(each(
            move || data.with(|p| p.results.clone()),
            |r| r.url.clone(),
            move |row| {
                let i = gui::Interaction::new();
                div()
                    .named("search-result")
                    .role(Role::Link)
                    .focusable()
                    .interaction(i)
                    .aria_label(move || Some(row.with_item(|r| r.title.clone())))
                    .cursor(Cursor::Pointer)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .min_width(0.0)
                    .radius(move || c.get().radius.lg)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| open(row.index()))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) {
                            open(row.index());
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        div()
                            .named("search-result-frame")
                            .aria_hidden(true)
                            .position(Position::Relative)
                            .aspect_ratio(4.0 / 3.0)
                            .width(pct(100.0))
                            .radius(move || c.get().radius.lg)
                            .overflow(Overflow::Hidden)
                            .border(1.0)
                            .border_color(move || {
                                if i.hovered() {
                                    c.get().border_hover
                                } else {
                                    c.get().border
                                }
                            })
                            .background(move || c.get().fill)
                            .child(dynamic_view(
                                move || Pic(row.with_item(|r| r.image.clone())),
                                |pic: &Pic| match &pic.0 {
                                    Some(src) => image(src.clone())
                                        .named("search-result-image")
                                        .position(Position::Absolute)
                                        .inset(0.0)
                                        .animation(motion::fade_in(0.2))
                                        .into_element(),
                                    None => Element::Empty,
                                },
                            )),
                    )
                    .child(
                        div()
                            .aria_hidden(true)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .padding_x(2.0)
                            .text_size(11.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(letter_tile(
                                c,
                                move || row.with_item(|r| initial(&r.shown_domain())),
                                move || row.with_item(|r| r.favicon.clone()),
                            ))
                            .child(
                                text_bound(move || {
                                    row.with_item(|r| r.site.clone().unwrap_or_else(|| r.shown_domain()))
                                })
                                .line_clamp(1),
                            ),
                    )
                    .child(
                        text_bound(move || row.with_item(|r| r.title.clone()))
                            .aria_hidden(true)
                            .padding_x(2.0)
                            .text_size(13.0)
                            .font_weight(500)
                            .line_clamp(1)
                            .underline(move || i.hovered()),
                    )
            },
        ))
}

/// Static blocks in the shape of the view: no shimmer.
fn skeleton(c: ChatcnHandle, v: SearchResultsVariant) -> Div {
    let bar = move |w: f32, h: f32| {
        div()
            .width(pct(w))
            .height(h)
            .radius(move || c.get().radius.xs)
            .background(move || c.get().fill)
    };
    let root = div()
        .named("search-results-skeleton")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column);
    match v {
        SearchResultsVariant::List => root.gap(24.0).children((0..3).map(move |_| {
            div()
                .named("search-results-skeleton-row")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(bar(30.0, 12.0))
                .child(bar(60.0, 16.0))
                .child(bar(100.0, 12.0))
                .child(bar(80.0, 12.0))
        })),
        SearchResultsVariant::Compact => root.gap(14.0).children((0..5).map(move |_| {
            div()
                .named("search-results-skeleton-row")
                .display(Display::Flex)
                .gap(10.0)
                .child(
                    div()
                        .size(16.0)
                        .radius(move || c.get().radius.xs)
                        .background(move || c.get().fill),
                )
                .child(bar(60.0, 14.0))
        })),
        SearchResultsVariant::Images => root.child(
            div()
                .display(Display::Grid)
                .grid_columns(vec![Track::Fr(1.0), Track::Fr(1.0), Track::Fr(1.0)])
                .gap(12.0)
                .children((0..6).map(move |_| {
                    div()
                        .named("search-results-skeleton-row")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(
                            div()
                                .aspect_ratio(4.0 / 3.0)
                                .width(pct(100.0))
                                .radius(move || c.get().radius.lg)
                                .background(move || c.get().fill),
                        )
                        .child(bar(70.0, 12.0))
                })),
        ),
    }
}

/// The error: a red icon beside "Search failed", what went wrong, and Retry search.
fn failed(c: ChatcnHandle, data: gui::Computed<SearchResultsProps>, latest: Latest<SearchResultsProps>) -> Div {
    div()
        .named("search-results-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Start)
        .gap(8.0)
        .padding_y(16.0)
        .text_size(13.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .font_weight(500)
                .child(
                    div()
                        .aria_hidden(true)
                        .icon_size(16.0)
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(Icon::CircleX)),
                )
                .child(text("Search failed")),
        )
        .child(
            text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                .named("search-results-error-text")
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("search-results-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry search")
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.error.is_some().then(|| p.on_retry.clone()).flatten()) {
                            let _ = f.call(());
                        }
                    })
            },
        ))
}
