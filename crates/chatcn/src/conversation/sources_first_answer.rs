//! Sources first answer (Pro): an answer that shows where it comes from before it says anything, a row of source
//! cards above the text, tied to the citations in it.
//!
//! While searching, skeleton cards hold the final geometry and the header shimmers; sources replace them one by one
//! as they arrive. Three cards show, then a card with the rest as stacked tiles and a count that opens them all in
//! place. Pointing at or focusing a card gives its citations in the answer the accent. [`cite_text`] turns `[1]`
//! markers in plain text into citation chips that open their source. A failed search says what that means for the
//! answer and offers a retry; an answer without a search says so in one quiet line.
//!
//! The cards are a list named by the source count, each a link named "Source 2: title, domain". A failed search is
//! an `alert`; the searching label is a polite live region. The linked highlight changes instantly; cards press to
//! 0.98; the shimmer on Searching is the only animation, static under reduced motion.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::style::{Track, Tracks};
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Interaction, Live, Model, Role, Signal, Span, Text, div, icon, span,
    text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use crate::content::domain_of;
use crate::conversation::parts::call;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The narrowest a card gets before the grid drops a column.
const CARD_MIN: f32 = 136.0;
/// The gap between cards.
const GAP: f32 = 8.0;
/// A card's height, skeleton or not.
const CARD_H: f32 = 76.0;

/// A source the answer cites; the first is `[1]`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AnswerSource {
    /// Its title.
    pub title: String,
    /// Its address.
    pub url: String,
}

impl AnswerSource {
    /// A source titled `title` at `url`.
    #[must_use]
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
        }
    }

    /// Its site, as the card writes it.
    #[must_use]
    pub fn domain(&self) -> String {
        domain_of(&self.url)
    }
}

/// Where the search is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SourcesStatus {
    /// Sources are being found; more may arrive.
    Searching,
    /// The sources are in and the answer is being written.
    Answering,
    /// Done.
    #[default]
    Done,
    /// The search failed.
    Error,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SourcesFirstLabels {
    /// While searching.
    pub searching: String,
    /// After the count of one source.
    pub source: String,
    /// After the count of sources.
    pub sources: String,
    /// Before the count of pages read ("read").
    pub read: String,
    /// After the count of pages read.
    pub pages: String,
    /// An answer without a search.
    pub no_search: String,
    /// A failed search.
    pub error: String,
    /// The retry.
    pub retry: String,
    /// Before a citation's number ("Source").
    pub cite: String,
    /// Folds the cards again.
    pub show_fewer: String,
    /// After the count of the rest ("more").
    pub more: String,
}

impl Default for SourcesFirstLabels {
    fn default() -> Self {
        Self {
            searching: "Searching".to_owned(),
            source: "source".to_owned(),
            sources: "sources".to_owned(),
            read: "read".to_owned(),
            pages: "pages".to_owned(),
            no_search: "Answered without searching".to_owned(),
            error: "Search failed, so this answer has no sources. Retry to check it against the web.".to_owned(),
            retry: "Retry search".to_owned(),
            cite: "Source".to_owned(),
            show_fewer: "Show fewer".to_owned(),
            more: "more".to_owned(),
        }
    }
}

impl SourcesFirstLabels {
    setters!(
        searching: String,
        source: String,
        sources: String,
        read: String,
        pages: String,
        no_search: String,
        error: String,
        retry: String,
        cite: String,
        show_fewer: String,
        more: String,
    );

    /// "7 sources".
    #[must_use]
    pub fn count(&self, n: usize) -> String {
        format!("{n} {}", if n == 1 { &self.source } else { &self.sources })
    }
}

/// What a sources first answer shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct SourcesFirstProps {
    /// The sources in citation order; may grow while searching (a value or a closure).
    pub sources: Value<Vec<AnswerSource>>,
    /// Where the search is (a value or a closure).
    pub status: Value<SourcesStatus>,
    /// Pages read in all, when more were read than kept (a value or a closure).
    pub read: Value<Option<usize>>,
    /// Cards before the overflow card. 3 by default.
    pub visible: usize,
    /// Skeleton cards while searching; `visible` when not given.
    pub expected: Option<usize>,
    /// Every string.
    pub labels: SourcesFirstLabels,
    /// Retry the search.
    pub on_retry: Option<Callback<()>>,
    /// Open source `i` (0-based) at its address.
    pub on_open: Option<Callback<(usize, String)>>,
}

impl Default for SourcesFirstProps {
    fn default() -> Self {
        Self {
            sources: Value::Fixed(Vec::new()),
            status: Value::Fixed(SourcesStatus::Done),
            read: Value::Fixed(None),
            visible: 3,
            expected: None,
            labels: SourcesFirstLabels::default(),
            on_retry: None,
            on_open: None,
        }
    }
}

impl SourcesFirstProps {
    setters!(visible: usize, expected: Option<usize>, labels: SourcesFirstLabels);

    /// Show `sources` (a value or a closure).
    #[must_use]
    pub fn new<M>(sources: impl IntoValue<Vec<AnswerSource>, M>) -> Self {
        Self {
            sources: sources.into_value(),
            ..Self::default()
        }
    }

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<SourcesStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`read`](Self::read): a value or a closure.
    #[must_use]
    pub fn read<M>(mut self, read: impl IntoValue<Option<usize>, M>) -> Self {
        self.read = read.into_value();
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_open`](Self::on_open): `f(index, url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(usize, String) + 'static) -> Self {
        self.on_open = Some(Callback::new(move |(i, url)| f(i, url)));
        self
    }
}

/// What the cards and the citations share: the sources, the card pointed at, and how to open one.
#[derive(Clone)]
struct SourcesLink {
    sources: Computed<Vec<AnswerSource>>,
    lit: Signal<Option<usize>>,
    open: Option<Callback<(usize, String)>>,
}

/// A sources first answer being built: whether every card shows is the caller's (`expanded`) or its own.
#[must_use]
pub struct SourcesFirstAnswer {
    props: SourcesFirstProps,
    expanded: Bind<bool>,
    body: Vec<Element>,
}

/// A sources first answer; the answer goes in with [`SourcesFirstAnswer::child`].
pub fn sources_first_answer(props: SourcesFirstProps) -> SourcesFirstAnswer {
    SourcesFirstAnswer {
        props,
        expanded: Bind::default_value(false),
        body: Vec::new(),
    }
}

impl SourcesFirstAnswer {
    /// Whether every card shows is the caller's, both ways.
    pub fn expanded(mut self, expanded: impl Into<Model<bool>>) -> Self {
        self.expanded = self.expanded.with_model(expanded);
        self
    }

    /// Every card shows at first (or not), kept by the element.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.expanded = self.expanded.with_default(expanded);
        self
    }

    /// Hears every change of the expanded state.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }

    /// The answer below the cards (a message's content, [`cite_text`]).
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.body.push(el.into_element());
        self
    }
}

/// The first letter of a site, for its tile.
fn letter(domain: &str) -> String {
    domain
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// A site's letter tile.
fn tile(c: ChatcnHandle, domain: &str) -> Div {
    let d = domain.to_owned();
    tile_of(c, move || d.clone())
}

/// A site's letter tile, the site read in a binding.
fn tile_of(c: ChatcnHandle, domain: impl Fn() -> String + 'static) -> Div {
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .size(16.0)
        .radius(move || c.get().radius.xs)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().fill_active)
        .border(1.0)
        .border_color(move || c.get().bg)
        .text_size(9.0)
        .font_weight(600)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || letter(&domain())))
}

/// The box every card shares, skeleton or not.
fn card_box(c: ChatcnHandle) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .min_width(0.0)
        .height(CARD_H)
        .padding(10.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
}

/// A card while its source has not arrived.
fn skeleton(c: ChatcnHandle) -> Div {
    let bar = move |w: f32| {
        div()
            .height(8.0)
            .width(pct(w))
            .radius(4.0)
            .background(move || c.get().fill_active)
    };
    card_box(c)
        .named("sources-first-skeleton")
        .aria_hidden(true)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(
                    div()
                        .size(16.0)
                        .radius(move || c.get().radius.xs)
                        .background(move || c.get().fill_active),
                )
                .child(bar(40.0)),
        )
        .child(div().height(2.0))
        .child(bar(80.0))
        .child(bar(55.0))
}

/// Source `i`'s card: a link, lit while it or one of its citations is pointed at. Its source is read in bindings
/// and at click time, so a source that changes in place (a later title or address) is the one shown and opened.
fn card(c: ChatcnHandle, link: &SourcesLink, i: usize, cite: String) -> Element {
    let SourcesLink { sources, lit, open } = link.clone();
    let title = move || sources.with(|s| s.get(i).map(|s| s.title.clone()).unwrap_or_default());
    let domain = move || sources.with(|s| s.get(i).map(AnswerSource::domain).unwrap_or_default());
    let n = i.saturating_add(1);
    let at = Interaction::new();
    let _lit = gui::watch(
        move || at.hovered() || at.focus_within(),
        move |on, _| {
            if *on {
                lit.set(Some(i));
            } else if lit.get_untracked() == Some(i) {
                lit.set(None);
            }
        },
    );
    let el = card_box(c)
        .named("sources-first-card")
        .interaction(at)
        .role(Role::Link)
        .focusable()
        .aria_label(move || Some(format!("{cite} {n}: {}, {}", title(), domain())))
        .cursor(Cursor::Pointer)
        .border(1.0)
        .border_color(move || {
            if lit.get() == Some(i) {
                c.get().accent
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .background(move || if at.hovered() { c.get().fill_hover } else { c.get().fill })
        .ring(move || at.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if let Some(url) = sources.with_untracked(|s| s.get(i).map(|s| s.url.clone())) {
                call(open.as_ref(), (i, url));
            }
        })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .min_width(0.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .child(tile_of(c, domain))
                .child(text_bound(domain).truncate(true).flex_grow(1.0).min_width(0.0))
                .child(text(n.to_string()).tabular_nums(true).flex_shrink(0.0)),
        )
        .child(
            text_bound(title)
                .text_size(13.0)
                .font_weight(500)
                .line_height(LineHeight::Px(18.0))
                .line_clamp(2)
                .text_color(move || c.get().fg),
        );
    motion::pressable(el, at, 0.98).into_element()
}

impl IntoElement for SourcesFirstAnswer {
    fn into_element(self) -> Element {
        let Self { props, expanded, body } = self;
        once::component(move || {
            let c = use_chatcn();
            let SourcesFirstProps {
                sources,
                status,
                read,
                visible,
                expected,
                labels,
                on_retry,
                on_open,
            } = props;
            let expanded = once::use_model(expanded);
            let sources = Computed::new(move || crate::read(&sources));
            let status = Computed::new(move || crate::read(&status));
            let read = Computed::new(move || crate::read(&read));
            let link = SourcesLink {
                sources,
                lit: Signal::new(None),
                open: on_open,
            };
            gui::provide(link.clone());
            let len = move || sources.with(Vec::len);
            let open = move || expanded.get().unwrap_or(false);
            // The rest fold into one card only when there are two or more of them.
            let folds = move || len() > visible.saturating_add(1);
            let shown = Computed::new(move || if folds() && !open() { visible } else { len() });
            let skeletons = Computed::new(move || {
                if status.get() == SourcesStatus::Searching {
                    expected.unwrap_or(visible).saturating_sub(len())
                } else {
                    0
                }
            });
            let searched = move || status.get() != SourcesStatus::Error && (len() > 0 || skeletons.get() > 0);
            let quiet = move || status.get() == SourcesStatus::Done && len() == 0;
            let width = Signal::new(0.0_f32);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::as_conversions,
                reason = "a column count"
            )]
            let columns = move || {
                let w = width.get();
                if w <= 0.0 {
                    4
                } else {
                    (((w + GAP) / (CARD_MIN + GAP)).floor() as usize).clamp(1, 4)
                }
            };
            let header_labels = labels.clone();
            let list_labels = labels.clone();
            let more_labels = labels.clone();
            let cite = labels.cite.clone();
            let card_link = link;
            let (no_search, error, retry_label, searching_word) = (
                labels.no_search.clone(),
                labels.error.clone(),
                labels.retry.clone(),
                labels.searching,
            );
            let header = div()
                .named("sources-first-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .min_height(20.0)
                .text_size(13.0)
                .child(show(
                    move || status.get() == SourcesStatus::Searching && len() == 0,
                    move || {
                        let t = text(searching_word.clone())
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted);
                        if motion::reduced() {
                            t
                        } else {
                            t.shimmer(motion::shimmer())
                        }
                    },
                ))
                .child(show(
                    move || len() > 0 && status.get() != SourcesStatus::Error,
                    move || {
                        let labels = header_labels.clone();
                        let pages = header_labels.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .child(
                                text_bound(move || labels.count(len()))
                                    .named("sources-first-count")
                                    .font_weight(500)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg),
                            )
                            .child(show(
                                move || read.get().is_some_and(|r| r > len()),
                                move || {
                                    let p = pages.clone();
                                    text_bound(move || format!("· {} {} {}", p.read, read.get().unwrap_or(0), p.pages))
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle)
                                },
                            ))
                    },
                ))
                .child(show(quiet, move || {
                    text(no_search.clone())
                        .named("sources-first-none")
                        .text_color(move || c.get().fg_subtle)
                }));
            let failure = show(
                move || status.get() == SourcesStatus::Error,
                move || {
                    let on_retry = on_retry.clone();
                    div()
                        .named("sources-first-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .icon_size(14.0)
                        .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
                        .child(text(error.clone()))
                        .when(on_retry.is_some(), |d| {
                            d.child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("sources-first-retry")
                                    .icon_start(icon(Icon::RotateCcw))
                                    .child(retry_label.clone())
                                    .on_click(move |_| call(on_retry.as_ref(), ())),
                            )
                        })
                },
            );
            let cards = div()
                .named("sources-first-cards")
                .role(Role::List)
                .aria_label(move || Some(list_labels.count(len())))
                .display(Display::Grid)
                .grid_columns(move || Tracks::repeat(columns(), Track::Fr(1.0)))
                .gap(GAP)
                .width(pct(100.0))
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (width.get_untracked() - b.width).abs() > 0.5 {
                        width.set(b.width);
                    }
                })
                .child(each(
                    move || (0..shown.get()).collect::<Vec<_>>(),
                    |i: &usize| *i,
                    move |row| {
                        let i = row.key();
                        div()
                            .role(Role::ListItem)
                            .min_width(0.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(card(c, &card_link, i, cite.clone()))
                    },
                ))
                .child(each(
                    move || (0..skeletons.get()).collect::<Vec<_>>(),
                    |i: &usize| *i,
                    move |_| skeleton(c),
                ))
                .child(show(folds, move || {
                    overflow(c, sources, visible, open, expanded, more_labels.clone())
                }));
            div()
                .named("sources-first-answer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .min_width(0.0)
                .child(header)
                .child(failure)
                .child(show(searched, move || cards.clone()))
                .children(body)
        })
        .into_element()
    }
}

/// The card that opens the rest in place, or folds them again.
fn overflow(
    c: ChatcnHandle,
    sources: Computed<Vec<AnswerSource>>,
    visible: usize,
    open: impl Fn() -> bool + Copy + 'static,
    expanded: once::UseModel<bool>,
    labels: SourcesFirstLabels,
) -> Div {
    let at = Interaction::new();
    let rest = move || sources.with(Vec::len).saturating_sub(visible);
    let spoken = labels.clone();
    let shown = labels.clone();
    let el = card_box(c)
        .named("sources-first-more")
        .interaction(at)
        .role(Role::Button)
        .focusable()
        .aria_expanded(move || Some(open()))
        .aria_label(move || {
            Some(if open() {
                spoken.show_fewer.clone()
            } else {
                let n = rest();
                format!(
                    "{n} {} {}",
                    spoken.more,
                    if n == 1 { &spoken.source } else { &spoken.sources }
                )
            })
        })
        .justify_content(Justify::Center)
        .cursor(Cursor::Pointer)
        .background(move || if at.hovered() { c.get().fill_hover } else { c.get().fill })
        .ring(move || at.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| expanded.set(!open()))
        .child(show(
            move || !open(),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(div().display(Display::Flex).child(each(
                        move || {
                            sources.with(|s| {
                                s.iter()
                                    .skip(visible)
                                    .take(4)
                                    .map(AnswerSource::domain)
                                    .enumerate()
                                    .collect::<Vec<_>>()
                            })
                        },
                        // Keyed by the tile's whole data: a new site at a place is a new tile.
                        Clone::clone,
                        move |row| {
                            let (k, d): (usize, String) = row.key();
                            tile(c, &d).margin_left(if k == 0 { 0.0 } else { -4.0 })
                        },
                    )))
                    .child({
                        let l = shown.clone();
                        text_bound(move || format!("+{} {}", rest(), l.more))
                            .named("sources-first-rest")
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted)
                    })
            },
        ))
        .child(show(open, move || {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
                .child(text(labels.show_fewer.clone()))
                .child(icon(Icon::ChevronUp).size(12.0))
        }));
    motion::pressable(el, at, 0.98)
}

/// The text with each `[n]` marker drawn as a citation chip that opens source `n`; inside a
/// [`sources_first_answer`], a chip takes the accent while its card is pointed at.
#[must_use]
pub fn cite_text<M>(text: impl IntoValue<String, M>) -> Text {
    let text = text.into_value();
    let c = use_chatcn();
    let link = gui::use_context::<SourcesLink>();
    text_spans(move || {
        let t = crate::read(&text);
        let lit = link.as_ref().and_then(|l| l.lit.get());
        let count = link.as_ref().map_or(usize::MAX, |l| l.sources.with(Vec::len));
        cite_spans(&t, count)
            .into_iter()
            .flat_map(|piece| match piece {
                Piece::Text(s) => vec![span(s)],
                // A space before the chip, as before a word.
                Piece::Cite(n) => vec![span(" "), chip(c, n, lit == Some(n.saturating_sub(1)), link.clone())],
            })
            .collect()
    })
    .text_size(15.0)
    .line_height(LineHeight::Px(24.0))
}

/// Text or a citation number.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Cite(usize),
}

/// `t` split at its `[n]` markers (1 to `count`); any other bracket stays text.
fn cite_spans(t: &str, count: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = t;
    while let Some(open) = rest.find('[') {
        let (before, from) = rest.split_at(open);
        plain.push_str(before);
        let digits = from.get(1..).map_or("", |s| s.split(']').next().unwrap_or(""));
        let closed = from.get(1..).is_some_and(|s| s.contains(']'));
        match digits.parse::<usize>() {
            Ok(n) if closed && n >= 1 && n <= count && digits.len() <= 3 => {
                let trimmed = plain.trim_end().len();
                plain.truncate(trimmed);
                if !plain.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut plain)));
                }
                out.push(Piece::Cite(n));
                rest = from.get(digits.len().saturating_add(2)..).unwrap_or("");
            }
            _ => {
                plain.push('[');
                rest = from.get(1..).unwrap_or("");
            }
        }
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push(Piece::Text(plain));
    }
    out
}

/// Citation `n`'s chip.
fn chip(c: ChatcnHandle, n: usize, lit: bool, link: Option<SourcesLink>) -> Span {
    let t = c.get();
    let s = span(format!("\u{a0}{n}\u{a0}"))
        .text_size(11.0)
        .tabular_nums(true)
        .radius(t.radius.xs)
        .background(if lit { t.accent.opacity(0.24) } else { t.fill_active })
        .text_color(if lit { t.fg } else { t.fg_muted });
    match link {
        Some(l) => s.cursor(Cursor::Pointer).on_click(move |_| {
            let i = n.saturating_sub(1);
            if let Some(url) = l.sources.with_untracked(|s| s.get(i).map(|s| s.url.clone())) {
                call(l.open.as_ref(), (i, url));
            }
        }),
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cite_markers_become_chips_only_in_range() {
        assert_eq!(
            cite_spans("a [1]. b [2] [9] [x]", 2),
            vec![
                Piece::Text("a".to_owned()),
                Piece::Cite(1),
                Piece::Text(". b".to_owned()),
                Piece::Cite(2),
                Piece::Text(" [9] [x]".to_owned()),
            ]
        );
        assert_eq!(cite_spans("open [", 3), vec![Piece::Text("open [".to_owned())]);
    }
}
