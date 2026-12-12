//! Document viewer: a document's pages as sheets in a box that scrolls, the cited passage marked and its paragraph set
//! in a stronger colour with a rule in the margin, and page navigation that follows the scroll.
//!
//! Give it a height (a panel, a dialog): the pages scroll inside. A new highlight scrolls its passage to the middle of
//! the view; the page buttons and the arrow keys on the pages scroll to a page; scrolling by hand moves the page
//! counter, a polite live region. Each sheet is a region labelled "Page 4"; the scroll area takes focus so the keyboard
//! can page and scroll. Every scroll is a jump: gui has no smooth programmatic scroll (filed), which is what the
//! keyboard and reduced motion get anyway.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, ScrollHandle, Signal, Span, div, icon, span,
    text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::contract::ChatcnPart;
use crate::research::parts::{Latest, find_ci};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// One page's extracted text: paragraphs separated by blank lines.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct DocumentPage {
    /// Its number, from 1.
    pub number: u32,
    /// Its text.
    pub text: String,
}

impl DocumentPage {
    setters!(number: u32, text: String);

    /// Page `number` holding `text`.
    #[must_use]
    pub fn new(number: u32, text: impl Into<String>) -> Self {
        Self {
            number,
            text: text.into(),
        }
    }

    /// Its paragraphs: the text split at blank lines, trimmed, empty ones dropped.
    #[must_use]
    pub fn paragraphs(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut now = String::new();
        for line in self.text.lines() {
            if line.trim().is_empty() {
                if !now.trim().is_empty() {
                    out.push(now.trim().to_owned());
                }
                now.clear();
            } else {
                if !now.is_empty() {
                    now.push('\n');
                }
                now.push_str(line);
            }
        }
        if !now.trim().is_empty() {
            out.push(now.trim().to_owned());
        }
        out
    }
}

/// A document a source points at.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct DocumentSource {
    /// Its title.
    pub title: String,
    /// Its file name.
    pub filename: Option<String>,
    /// How many pages it has; the last page given when `None`.
    pub page_count: Option<u32>,
    /// The pages whose text is known.
    pub pages: Vec<DocumentPage>,
    /// The original, for Open original.
    pub url: Option<String>,
}

impl DocumentSource {
    setters!(
        title: String,
        filename: Option<String>,
        page_count: Option<u32>,
        pages: Vec<DocumentPage>,
        url: Option<String>,
    );

    /// A document titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// How many pages it has.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.page_count
            .unwrap_or_else(|| self.pages.iter().map(|p| p.number).max().unwrap_or(0))
    }

    /// The page numbers whose text is here, in order.
    #[must_use]
    pub fn numbers(&self) -> Vec<u32> {
        let mut n: Vec<u32> = self.pages.iter().map(|p| p.number).collect();
        n.sort_unstable();
        n.dedup();
        n
    }
}

/// The document a `source-document` part names (its title and file name; add pages when you have the text).
#[must_use]
pub fn document_from_part(part: &ChatcnPart) -> Option<DocumentSource> {
    match part {
        ChatcnPart::SourceDocument { title, filename, .. } => Some(DocumentSource {
            title: title.clone(),
            filename: filename.clone(),
            ..DocumentSource::default()
        }),
        _ => None,
    }
}

/// The passage to mark: on `page`, the first paragraph holding `quote` (case-insensitive).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct DocumentHighlight {
    /// The page it is on.
    pub page: u32,
    /// The words to mark.
    pub quote: String,
}

impl DocumentHighlight {
    /// `quote` on `page`.
    #[must_use]
    pub fn new(page: u32, quote: impl Into<String>) -> Self {
        Self {
            page,
            quote: quote.into(),
        }
    }

    /// The paragraph of `page` it marks, and the byte range of the quote in it.
    #[must_use]
    pub fn find(&self, page: &DocumentPage) -> Option<(usize, (usize, usize))> {
        if page.number != self.page {
            return None;
        }
        page.paragraphs()
            .iter()
            .enumerate()
            .find_map(|(i, p)| find_ci(p, &self.quote).map(|r| (i, r)))
    }
}

/// What a document viewer shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct DocumentViewerProps {
    /// The document.
    pub document: DocumentSource,
    /// The passage to mark and scroll to.
    pub highlight: Option<DocumentHighlight>,
    /// Page skeletons while the text loads.
    pub loading: bool,
    /// What went wrong.
    pub error: Option<String>,
    /// Retry, for the error.
    pub on_retry: Option<Callback<()>>,
    /// Close, a button in the header.
    pub on_close: Option<Callback<()>>,
    /// Open the original (its url), a button in the header when the document has one.
    pub on_open_original: Option<Callback<String>>,
}

impl DocumentViewerProps {
    setters!(
        document: DocumentSource,
        highlight: Option<DocumentHighlight>,
        loading: bool,
        error: Option<String>,
    );

    /// A viewer of `document`.
    #[must_use]
    pub fn new(document: DocumentSource) -> Self {
        Self {
            document,
            ..Self::default()
        }
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_close`](Self::on_close).
    #[must_use]
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_open_original`](Self::on_open_original): `f(url)`.
    #[must_use]
    pub fn on_open_original(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_original = Some(Callback::new(f));
        self
    }
}

/// A document viewer being built: the page is the caller's (`page`) or its own (`default_page`).
#[must_use]
pub struct DocumentViewer {
    props: Value<DocumentViewerProps>,
    page: Bind<u32>,
}

/// A document viewer showing `props` (a value or a closure).
pub fn document_viewer<M>(props: impl IntoValue<DocumentViewerProps, M>) -> DocumentViewer {
    DocumentViewer {
        props: props.into_value(),
        page: Bind::default(),
    }
}

impl DocumentViewer {
    /// The page is the caller's, both ways.
    pub fn page(mut self, page: impl Into<Model<u32>>) -> Self {
        self.page = self.page.with_model(page);
        self
    }

    /// The page to start on, kept by the viewer.
    pub fn default_page(mut self, page: u32) -> Self {
        self.page = self.page.with_default(page);
        self
    }

    /// Hears each change of page.
    pub fn on_page_change(mut self, f: impl Into<Callback<u32>>) -> Self {
        self.page = self.page.on_change(f);
        self
    }
}

/// What the body shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    Loading,
    Failed,
    Pages,
}

/// Where a scroll is asked to go, once the layout can say where that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    Page(u32),
    Mark,
}

/// A measured sheet: its page, its top in the content, its height.
type Sheet = (u32, f32, f32);

impl IntoElement for DocumentViewer {
    fn into_element(self) -> Element {
        let Self { props, page } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let page = once::use_model(page);
            let numbers = Computed::new(move || data.with(|p| p.document.numbers()));
            let count = Computed::new(move || data.with(|p| p.document.count()));
            // The first highlight's page, shown at once and told to the owner once the sheets are laid out (a
            // render writes no model).
            let first_page: Signal<Option<u32>> =
                Signal::new(gui::untrack(|| data.with(|p| p.highlight.as_ref().map(|h| h.page))));
            let current = move || {
                first_page
                    .get()
                    .unwrap_or_else(|| page.get().flatten_page(numbers.get().first().copied().unwrap_or(1)))
            };
            let body = Computed::new(move || {
                data.with(|p| {
                    if p.loading {
                        Body::Loading
                    } else if p.error.is_some() {
                        Body::Failed
                    } else {
                        Body::Pages
                    }
                })
            });
            let highlight = Computed::new(move || data.with(|p| p.highlight.clone()));
            let scroll = ScrollHandle::new();
            let sheets: Signal<Vec<Sheet>> = Signal::new(Vec::new());
            let mark: Signal<Option<(f32, f32)>> = Signal::new(None);
            let want: Signal<Option<Want>> = Signal::new(None);
            // The page the scroll last put on the counter: a page change that is not it scrolls there.
            let spied: Signal<Option<u32>> = Signal::new(None);
            // A scroll this viewer asked for and has not seen land yet.
            let ours = Signal::new(false);
            if let Some(p) = first_page.get_untracked() {
                spied.set(Some(p));
                want.set(Some(Want::Mark));
            } else {
                // The page shown first (the owner's, or `default_page`) is where the view starts, not only what the
                // counter says.
                let first = gui::untrack(|| numbers.get().first().copied().unwrap_or(1));
                let start = page.get_untracked().flatten_page(first);
                if start != first {
                    spied.set(Some(start));
                    want.set(Some(Want::Page(start)));
                }
            }
            let _on_highlight = gui::watch(
                move || highlight.get(),
                move |h, _| {
                    if let Some(h) = h {
                        spied.set(Some(h.page));
                        page.set(h.page);
                        mark.set(None);
                        want.set(Some(Want::Mark));
                    }
                },
            );
            let _on_page = gui::watch(current, move |p, _| {
                if spied.get_untracked() != Some(*p) {
                    want.set(Some(Want::Page(*p)));
                }
            });
            // A scroll asked for runs once the sheets (or the mark) are measured.
            let _go = gui::watch(
                move || (want.get(), sheets.get(), mark.get()),
                move |(w, all, m), _| {
                    if let Some(p) = first_page.get_untracked() {
                        first_page.set(None);
                        page.set(p);
                    }
                    let Some(w) = *w else {
                        return;
                    };
                    let view_h = scroll.layout().map_or(0.0, |l| l.bounds.height);
                    let target = match w {
                        Want::Page(p) => all.iter().find(|s| s.0 == p).map(|s| (s.1 - 16.0).max(0.0)),
                        Want::Mark => m.map(|(top, h)| (top - (view_h - h) / 2.0).max(0.0)),
                    };
                    if let Some(y) = target {
                        want.set(None);
                        if (scroll.offset().1 - y).abs() >= 0.5 {
                            ours.set(true);
                            scroll.scroll_to((0.0, y));
                        }
                    }
                },
            );
            // Scrolling by hand moves the counter to the page that fills the top third of the view.
            let _spy = gui::watch(
                move || (scroll.offset().1, scroll.wheels()),
                move |(y, wheels), (_, previous)| {
                    // The move this viewer made is not the reader's: the counter keeps the page it went to.
                    let wheeled = wheels != previous;
                    if ours.get_untracked() && !wheeled {
                        ours.set(false);
                        return;
                    }
                    ours.set(false);
                    if want.get_untracked().is_some() {
                        return;
                    }
                    let view_h = scroll.layout().map_or(0.0, |l| l.bounds.height);
                    let line = y + view_h / 3.0;
                    let all = sheets.get_untracked();
                    let at = all.iter().rfind(|s| s.1 <= line).map(|s| s.0);
                    if let Some(p) = at
                        && page.get_untracked().flatten_page(0) != p
                    {
                        spied.set(Some(p));
                        page.set(p);
                    }
                },
            );
            let step = move |by: i32| {
                let all = numbers.get_untracked();
                let now = page.get_untracked().flatten_page(all.first().copied().unwrap_or(1));
                let next = if by < 0 {
                    all.iter().rev().find(|n| **n < now).copied()
                } else {
                    all.iter().find(|n| **n > now).copied()
                };
                if let Some(n) = next {
                    spied.set(None);
                    page.set(n);
                }
            };
            let header = header(c, data, latest, current, count, numbers, step);
            let direction = ::primitives::direction::use_direction(None);
            let pages_view = div()
                .named("document-viewer-pages")
                .role(Role::Region)
                .aria_label(Some("Pages".to_owned()))
                .track_scroll(&scroll)
                .focusable()
                .flex_grow(1.0)
                .min_height(0.0)
                .overflow(Overflow::Scroll)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .padding(16.0)
                .background(move || c.get().bg_subtle)
                .on_key_down(move |ev| {
                    let rtl = direction.get() == gui::Direction::Rtl;
                    if ev.is(NamedKey::ArrowLeft) {
                        step(if rtl { 1 } else { -1 });
                        true
                    } else if ev.is(NamedKey::ArrowRight) {
                        step(if rtl { -1 } else { 1 });
                        true
                    } else {
                        false
                    }
                })
                .child(dynamic_view(
                    move || body.get(),
                    move |b: &Body| match b {
                        Body::Loading => skeletons(c).into_element(),
                        Body::Failed => failed(c, data, latest).into_element(),
                        Body::Pages => each(
                            move || data.with(|p| p.document.pages.clone()),
                            |p| p.number,
                            move |row| sheet(c, row, highlight, scroll, sheets, mark),
                        )
                        .into_element(),
                    },
                ));
            div()
                .named("document-viewer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .height(pct(100.0))
                .min_height(0.0)
                .text_color(move || c.get().fg)
                .child(header)
                .child(pages_view)
        })
        .into_element()
    }
}

/// A page model's value, or `or`.
trait PageOr {
    fn flatten_page(self, or: u32) -> u32;
}

impl PageOr for Option<u32> {
    fn flatten_page(self, or: u32) -> u32 {
        self.filter(|p| *p > 0).unwrap_or(or)
    }
}

/// The file glyph, the title and file name; the page counter between Previous and Next; Open original; Close.
fn header(
    c: ChatcnHandle,
    data: Computed<DocumentViewerProps>,
    latest: Latest<DocumentViewerProps>,
    current: impl Fn() -> u32 + Copy + 'static,
    count: Computed<u32>,
    numbers: Computed<Vec<u32>>,
    step: impl Fn(i32) + Copy + 'static,
) -> Div {
    let first = move || numbers.with(|n| n.first().is_none_or(|f| current() <= *f));
    let last = move || numbers.with(|n| n.last().is_none_or(|l| current() >= *l));
    let nav = |name: &'static str, label: &'static str, glyph: Icon, by: i32, off: Computed<bool>| {
        button(ButtonVariant::Ghost, ButtonSize::IconXs)
            .named(name)
            .aria_label(Some(label.to_owned()))
            .disabled(move || off.get())
            .child(icon(glyph))
            .on_click(move |_| step(by))
    };
    let at_first = Computed::new(first);
    let at_last = Computed::new(last);
    div()
        .named("document-viewer-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(16.0)
        .height(56.0)
        .flex_shrink(0.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            div()
                .aria_hidden(true)
                .icon_size(16.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::FileText)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.document.title.clone()))
                        .named("document-viewer-title")
                        .role(Role::Heading)
                        .text_size(13.0)
                        .font_weight(500)
                        .line_clamp(1),
                )
                .child(show(
                    move || data.with(|p| p.document.filename.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.document.filename.clone().unwrap_or_default()))
                            .text_size(11.0)
                            .line_clamp(1)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(nav(
            "document-viewer-previous",
            "Previous page",
            Icon::ChevronLeft,
            -1,
            at_first,
        ))
        .child(
            text_bound(move || format!("{} of {}", current(), count.get()))
                .named("document-viewer-counter")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .aria_label(move || Some(format!("Page {} of {}", current(), count.get())))
                .tabular_nums(true)
                .text_size(12.0)
                .nowrap(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(nav("document-viewer-next", "Next page", Icon::ChevronRight, 1, at_last))
        .child(show(
            move || data.with(|p| p.document.url.is_some() && p.on_open_original.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::IconXs)
                    .named("document-viewer-original")
                    .aria_label(Some("Open original".to_owned()))
                    .child(icon(Icon::ExternalLink))
                    .on_click(move |_| {
                        if let Some((f, url)) =
                            latest.now(|p| Some((p.on_open_original.clone()?, p.document.url.clone()?)))
                        {
                            let _ = f.call(url);
                        }
                    })
            },
        ))
        .child(show(
            move || data.with(|p| p.on_close.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::IconXs)
                    .named("document-viewer-close")
                    .aria_label(Some("Close".to_owned()))
                    .child(icon(Icon::X))
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.on_close.clone()) {
                            let _ = f.call(());
                        }
                    })
            },
        ))
}

/// The marked paragraph's spans: the quote on a fill, the rest in full ink.
fn marked(t: &ChatcnTokens, text: &str, (a, b): (usize, usize)) -> Vec<Span> {
    vec![
        span(text.get(..a).unwrap_or_default().to_owned()),
        span(text.get(a..b).unwrap_or_default().to_owned())
            .background(t.fill_active)
            .radius(t.radius.xs),
        span(text.get(b..).unwrap_or_default().to_owned()),
    ]
}

/// One sheet: a region labelled by its page, its paragraphs, and its number under them.
fn sheet(
    c: ChatcnHandle,
    row: gui::component::Row<DocumentPage, u32>,
    highlight: Computed<Option<DocumentHighlight>>,
    scroll: ScrollHandle,
    sheets: Signal<Vec<Sheet>>,
    mark: Signal<Option<(f32, f32)>>,
) -> Div {
    let number = row.key();
    let hit = Computed::new(move || {
        let h = highlight.get()?;
        row.with_item(|p| h.find(p))
    });
    // A sheet that leaves takes its measure with it.
    gui::on_cleanup(move || {
        if sheets.is_alive() {
            sheets.update(|s| s.retain(|e| e.0 != number));
        }
    });
    // Where a box measured in the window sits in the scrolled content.
    let in_content = move |y: f32| scroll.layout().map_or(y, |l| y - l.bounds.y + l.offset.1);
    div()
        .named("document-viewer-sheet")
        .role(Role::Region)
        .aria_label(Some(format!("Page {number}")))
        .flex_shrink(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .padding_x(40.0)
        .padding_top(40.0)
        .padding_bottom(16.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .text_size(13.0)
        .line_height(LineHeight::Px(24.0))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let y = gui::untrack(|| in_content(b.y));
            let entry = (number, y, b.height);
            if sheets.with_untracked(|s| !s.contains(&entry)) {
                sheets.update(|s| {
                    s.retain(|e| e.0 != number);
                    s.push(entry);
                    s.sort_by_key(|e| e.0);
                });
            }
        })
        .child(each(
            move || {
                row.with_item(DocumentPage::paragraphs)
                    .into_iter()
                    .enumerate()
                    .collect::<Vec<_>>()
            },
            |(i, _): &(usize, String)| *i,
            move |para| {
                let at = para.key();
                let is_mark = move || hit.get().is_some_and(|(i, _)| i == at);
                let heading = move || para.with_item(|(_, t)| t.starts_with("# "));
                text_spans(move || {
                    let t = c.get();
                    para.with_item(|(_, text)| match hit.get() {
                        Some((i, range)) if i == at => marked(&t, text, range),
                        _ => vec![span(text.trim_start_matches("# ").to_owned())],
                    })
                })
                .named("document-viewer-paragraph")
                .role(move || if is_mark() { Role::Mark } else { Role::Paragraph })
                .font_weight(move || if heading() { 600 } else { 400 })
                .text_size(move || if heading() { 15.0 } else { 13.0 })
                .text_color(move || {
                    if is_mark() || heading() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .border_left(move || if is_mark() { 2.0 } else { 0.0 })
                .border_color(move || c.get().fg)
                .padding_left(move || if is_mark() { 18.0 } else { 0.0 })
                .margin_left(move || if is_mark() { -20.0 } else { 0.0 })
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if gui::untrack(is_mark) {
                        let at = (gui::untrack(|| in_content(b.y)), b.height);
                        if mark.get_untracked() != Some(at) {
                            mark.set(Some(at));
                        }
                    }
                })
            },
        ))
        .child(
            text(number.to_string())
                .aria_hidden(true)
                .align_self(Align::Center)
                .text_size(11.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
}

/// Two page skeletons: static bars, no shimmer.
fn skeletons(c: ChatcnHandle) -> Div {
    let bar = move |w: f32| {
        div()
            .width(pct(w))
            .height(12.0)
            .radius(move || c.get().radius.xs)
            .background(move || c.get().fill)
    };
    div()
        .named("document-viewer-loading")
        .aria_label(Some("Loading pages".to_owned()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .children((0..2).map(move |_| {
            div()
                .named("document-viewer-skeleton")
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .padding(40.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .child(bar(40.0))
                .child(bar(100.0))
                .child(bar(95.0))
                .child(bar(70.0))
        }))
}

/// The error: what went wrong and Retry.
fn failed(c: ChatcnHandle, data: Computed<DocumentViewerProps>, latest: Latest<DocumentViewerProps>) -> Div {
    div()
        .named("document-viewer-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(10.0)
        .padding(40.0)
        .text_size(13.0)
        .child(
            div()
                .aria_hidden(true)
                .icon_size(20.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::FileWarning)),
        )
        .child(text("This document could not be opened").font_weight(500))
        .child(
            text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())).text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("document-viewer-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry")
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.error.is_some().then(|| p.on_retry.clone()).flatten()) {
                            let _ = f.call(());
                        }
                    })
            },
        ))
}
