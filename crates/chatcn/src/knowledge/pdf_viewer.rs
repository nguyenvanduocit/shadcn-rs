//! A PDF viewer that draws pages from the text a parser extracted (or a page image the app describes), with
//! cited spans, highlights, find, zoom that keeps the page, and page thumbnails.
//!
//! No PDF library: a page is typed input. Text pages are laid out as the printed page in em units, so every zoom
//! is the same page; an image page is drawn as its sheet with the description the app gives (gui has no PDF or
//! page image raster here, filed). Every scroll is a jump: gui has no smooth programmatic scroll (filed by the
//! document viewer), which is what the keyboard and reduced motion get anyway.

use gui::component::{dynamic_view, each, once, show};
use gui::list::{Anchor, ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Key, KeyEvent, Live, NamedKey, Role, Signal, Span, div,
    icon, span, text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::notebook_parts::{col, fl, row};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// What a text block is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PdfBlockKind {
    /// Body text.
    #[default]
    Paragraph,
    /// A heading.
    Heading,
    /// A bulleted list item.
    ListItem,
}

/// A block of a page's extracted text, in reading order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfBlock {
    /// Its text.
    pub text: String,
    /// What it is.
    pub kind: PdfBlockKind,
}

impl PdfBlock {
    /// A paragraph.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: PdfBlockKind::Paragraph,
        }
    }
    /// A heading.
    #[must_use]
    pub fn heading(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: PdfBlockKind::Heading,
        }
    }
    /// A list item.
    #[must_use]
    pub fn item(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: PdfBlockKind::ListItem,
        }
    }
}

/// A scanned page the app rendered: its size and what it shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfPageImage {
    /// Width over height, in thousandths (`773` for US Letter portrait).
    pub aspect_milli: u32,
    /// What the page shows, read in place of the image.
    pub alt: String,
}

/// A page: extracted text blocks, or an image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfPage {
    /// Its number, from 1.
    pub number: u32,
    /// Its text, in reading order.
    pub blocks: Vec<PdfBlock>,
    /// A rendered page, when it has no text.
    pub image: Option<PdfPageImage>,
}

impl PdfPage {
    /// Page `number` with `blocks`.
    #[must_use]
    pub fn new(number: u32, blocks: Vec<PdfBlock>) -> Self {
        Self {
            number,
            blocks,
            image: None,
        }
    }
    setters!(image: Option<PdfPageImage>);
}

/// A document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfDocument {
    /// Its title.
    pub title: String,
    /// Its file name.
    pub filename: Option<String>,
    /// Its pages.
    pub pages: Vec<PdfPage>,
}

impl PdfDocument {
    /// A document.
    #[must_use]
    pub fn new(title: impl Into<String>, pages: Vec<PdfPage>) -> Self {
        Self {
            title: title.into(),
            filename: None,
            pages,
        }
    }
    setters!(filename: Option<String>);
}

/// A rectangle on a page, in thousandths of the page's width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfRect {
    /// Left edge.
    pub x: u16,
    /// Top edge.
    pub y: u16,
    /// Width.
    pub w: u16,
    /// Height.
    pub h: u16,
}

impl PdfRect {
    /// A rectangle in thousandths of the page.
    #[must_use]
    pub fn new(x: u16, y: u16, w: u16, h: u16) -> Self {
        Self { x, y, w, h }
    }
}

/// A cited passage: the exact quote on a text page, or rectangles on a scanned one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfSpan {
    /// Unique id.
    pub id: String,
    /// Its page.
    pub page: u32,
    /// The quoted text, matched ignoring case.
    pub quote: Option<String>,
    /// Its rectangles on a scanned page.
    pub rects: Vec<PdfRect>,
    /// A short label.
    pub label: Option<String>,
}

impl PdfSpan {
    /// A span quoting `quote` on `page`.
    #[must_use]
    pub fn quote(id: impl Into<String>, page: u32, quote: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            page,
            quote: Some(quote.into()),
            rects: Vec::new(),
            label: None,
        }
    }
    setters!(rects: Vec<PdfRect>, label: Option<String>);
}

/// A reader's highlight.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PdfHighlight {
    /// Unique id.
    pub id: String,
    /// Its page.
    pub page: u32,
    /// The highlighted text.
    pub quote: String,
}

impl PdfHighlight {
    /// A highlight.
    #[must_use]
    pub fn new(id: impl Into<String>, page: u32, quote: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            page,
            quote: quote.into(),
        }
    }
}

/// The zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PdfZoom {
    /// The page fits the view's width.
    #[default]
    Fit,
    /// A scale: 1 is 100%.
    Scale(f32),
}

const STEPS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];

impl PdfZoom {
    fn label(self) -> String {
        match self {
            Self::Fit => "Fit".into(),
            Self::Scale(z) => format!("{}%", super::notebook_parts::narrow(f64::from(z) * 100.0).round()),
        }
    }
}

/// What the viewer shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PdfViewerProps {
    /// The document.
    pub document: PdfDocument,
    /// Cited passages.
    pub spans: Vec<PdfSpan>,
    /// The marked span: a new one scrolls to its page.
    pub active_span: Option<String>,
    /// Opening the file.
    pub loading: bool,
    /// Opening failed (a password, a broken file): what to tell the reader.
    pub error: Option<String>,
}

impl PdfViewerProps {
    /// A viewer of `document`.
    #[must_use]
    pub fn new(document: PdfDocument) -> Self {
        Self {
            document,
            ..Self::default()
        }
    }
    setters!(spans: Vec<PdfSpan>, active_span: Option<String>, loading: bool, error: Option<String>);
}

/// Every case-insensitive match of `needle` in `hay`, as byte ranges, not overlapping.
#[must_use]
pub fn pdf_find_all(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let needle: Vec<char> = needle.trim().chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = hay.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let mut j = i;
        let mut k = 0;
        let mut ok = true;
        while k < needle.len() {
            let Some(&(_, ch)) = chars.get(j) else {
                ok = false;
                break;
            };
            for low in ch.to_lowercase() {
                if needle.get(k) != Some(&low) {
                    ok = false;
                    break;
                }
                k = k.saturating_add(1);
            }
            if !ok {
                break;
            }
            j = j.saturating_add(1);
        }
        if ok && k == needle.len() {
            let start = chars.get(i).map_or(hay.len(), |c| c.0);
            let end = chars.get(j).map_or(hay.len(), |c| c.0);
            out.push((start, end));
            i = j.max(i.saturating_add(1));
        } else {
            i = i.saturating_add(1);
        }
    }
    out
}

/// A find result: page, block index and byte range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfMatch {
    /// The page number.
    pub page: u32,
    /// The block on it.
    pub block: usize,
    /// The byte range in the block.
    pub range: (usize, usize),
}

/// Every match of `query` in `document`, in reading order.
#[must_use]
pub fn pdf_find(document: &PdfDocument, query: &str) -> Vec<PdfMatch> {
    document
        .pages
        .iter()
        .flat_map(|p| {
            p.blocks.iter().enumerate().flat_map(move |(b, block)| {
                pdf_find_all(&block.text, query).into_iter().map(move |range| PdfMatch {
                    page: p.number,
                    block: b,
                    range,
                })
            })
        })
        .collect()
}

/// A PDF viewer being built.
#[must_use]
pub struct PdfViewer {
    props: gui::value::Value<PdfViewerProps>,
    page: Bind<u32>,
    zoom: Bind<PdfZoom>,
    highlights: Bind<Vec<PdfHighlight>>,
    on_span_click: Option<Callback<String>>,
    on_retry: Option<Callback<()>>,
}

/// Read a document's pages with its cited passages.
pub fn pdf_viewer<M>(props: impl IntoValue<PdfViewerProps, M>) -> PdfViewer {
    PdfViewer {
        props: props.into_value(),
        page: Bind::default_value(1),
        zoom: Bind::default_value(PdfZoom::Fit),
        highlights: Bind::default_value(Vec::new()),
        on_span_click: None,
        on_retry: None,
    }
}

impl PdfViewer {
    /// Bind the current page; setting it scrolls there.
    pub fn page(mut self, model: impl Into<gui::Model<u32>>) -> Self {
        self.page = self.page.with_model(model);
        self
    }
    /// The page shown first.
    pub fn default_page(mut self, page: u32) -> Self {
        self.page = self.page.with_default(page);
        self
    }
    /// Hear the page change, scrolling included.
    pub fn on_page_change(mut self, f: impl Fn(u32) + 'static) -> Self {
        self.page = self.page.on_change(f);
        self
    }
    /// Bind the zoom.
    pub fn zoom(mut self, model: impl Into<gui::Model<PdfZoom>>) -> Self {
        self.zoom = self.zoom.with_model(model);
        self
    }
    /// The zoom at first.
    pub fn default_zoom(mut self, zoom: PdfZoom) -> Self {
        self.zoom = self.zoom.with_default(zoom);
        self
    }
    /// Hear zoom changes.
    pub fn on_zoom_change(mut self, f: impl Fn(PdfZoom) + 'static) -> Self {
        self.zoom = self.zoom.on_change(f);
        self
    }
    /// Bind the highlights.
    pub fn highlights(mut self, model: impl Into<gui::Model<Vec<PdfHighlight>>>) -> Self {
        self.highlights = self.highlights.with_model(model);
        self
    }
    /// The highlights at first, kept by the viewer.
    pub fn default_highlights(mut self, highlights: Vec<PdfHighlight>) -> Self {
        self.highlights = self.highlights.with_default(highlights);
        self
    }
    /// Hear highlight changes (a highlight removed).
    pub fn on_highlights_change(mut self, f: impl Fn(Vec<PdfHighlight>) + 'static) -> Self {
        self.highlights = self.highlights.on_change(f);
        self
    }
    /// Hear a cited span pressed in the page.
    pub fn on_span_click(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_span_click = Some(Callback::new(f));
        self
    }
    /// Ask to open the file again after an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// What a range of a block is marked as, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MarkKind {
    Current,
    Active,
    Span,
    Highlight,
    Found,
}

/// The ranges of `text` to mark, without overlaps (the stronger kind wins), in order.
fn marks_of(mut all: Vec<((usize, usize), MarkKind)>) -> Vec<((usize, usize), MarkKind)> {
    all.sort_by_key(|(r, k)| (*k, r.0));
    let mut kept: Vec<((usize, usize), MarkKind)> = Vec::new();
    for (r, k) in all {
        if kept.iter().all(|(o, _)| r.1 <= o.0 || r.0 >= o.1) {
            kept.push((r, k));
        }
    }
    kept.sort_by_key(|(r, _)| r.0);
    kept
}

fn spans_for(t: &ChatcnTokens, text: &str, marks: &[((usize, usize), MarkKind)]) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = 0;
    for &((a, b), kind) in marks {
        if a > at {
            out.push(span(text.get(at..a).unwrap_or_default().to_owned()));
        }
        let piece = span(text.get(a..b).unwrap_or_default().to_owned()).radius(t.radius.xs);
        out.push(match kind {
            MarkKind::Current => piece.background(t.primary).text_color(t.primary_fg),
            MarkKind::Active => piece
                .background(t.accent.opacity(0.35))
                .text_color(t.fg)
                .underline(true),
            MarkKind::Span => piece.background(t.accent.opacity(0.18)).underline(true),
            MarkKind::Highlight => piece.background(t.status.amber.fg.opacity(0.3)),
            MarkKind::Found => piece.background(t.fill_active),
        });
        at = b.max(at);
    }
    if at < text.len() {
        out.push(span(text.get(at..).unwrap_or_default().to_owned()));
    }
    out
}

/// What a sheet needs from the viewer.
#[derive(Clone, Copy)]
struct Shared {
    c: ChatcnHandle,
    data: Computed<PdfViewerProps>,
    highlights: Computed<Vec<PdfHighlight>>,
    found: Computed<Vec<PdfMatch>>,
    current: Computed<Option<PdfMatch>>,
    scale: Computed<f32>,
}

/// The gap between two sheets.
const SHEET_GAP: f32 = 16.0;
/// A thumbnail row: the thumbnail, its number and the gap.
const THUMB_ROW: f32 = 146.0;

/// One em at 100%.
const EM: f32 = 13.0;
/// A page's width and side margin, in em.
const PAGE_EM: f32 = 46.0;
const MARGIN_EM: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Body {
    Loading,
    Failed,
    Empty,
    Pages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Pages,
    Highlights,
}

impl IntoElement for PdfViewer {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let page = once::use_model(self.page.clone());
            let zoom = once::use_model(self.zoom.clone());
            let marks = once::use_model(self.highlights.clone());
            let c = use_chatcn();
            let highlights = Computed::new(move || marks.get().unwrap_or_default());
            let query = Signal::new(String::new());
            let at = Signal::new(0_usize);
            // A new query starts at its first result.
            let _new_query = gui::watch(
                move || query.get(),
                move |_, _| {
                    if at.get_untracked() != 0 {
                        at.set(0);
                    }
                },
            );
            let found = Computed::new(move || {
                let q = query.get();
                data.with(|p| pdf_find(&p.document, &q))
            });
            let current = Computed::new(move || {
                let i = at.get();
                found.with(|f| {
                    if f.is_empty() {
                        None
                    } else {
                        f.get(i.checked_rem(f.len()).unwrap_or(0)).copied()
                    }
                })
            });
            let view_w = Signal::new(0.0_f32);
            let scale = Computed::new(move || match zoom.get().unwrap_or_default() {
                PdfZoom::Fit => ((view_w.get() - 32.0) / (PAGE_EM * EM)).clamp(0.25, 4.0),
                PdfZoom::Scale(z) => z.clamp(0.25, 4.0),
            });
            // The sheets and the thumbnails are windowed lists: a long document builds only the pages in view.
            let list = ListState::new(PAGE_EM * EM * 1.294 + SHEET_GAP);
            let thumbs = ListState::new(THUMB_ROW);
            // The row a program jump put at the top: while the view rests there, its page is the current page.
            let jumped: Signal<Option<u64>> = Signal::new(None);
            let spied: Signal<Option<u32>> = Signal::new(None);
            let shared = Shared {
                c,
                data,
                highlights,
                found,
                current,
                scale,
            };
            let count = Computed::new(move || data.with(|p| p.document.pages.len()));
            let numbers =
                Computed::new(move || data.with(|p| p.document.pages.iter().map(|p| p.number).collect::<Vec<_>>()));
            let shown_page = Computed::new(move || {
                let first = numbers.with(|n| n.first().copied().unwrap_or(1));
                page.get().filter(|p| numbers.with(|n| n.contains(p))).unwrap_or(first)
            });
            // Bring page `n` to the top of the view, and its thumbnail into view.
            let jump = move |n: u32| {
                let Some(row) = numbers.with_untracked(|all| all.iter().position(|x| *x == n)) else {
                    return;
                };
                let row = u64::try_from(row).unwrap_or(0);
                jumped.set(Some(row));
                list.scroll_to_row(row);
                thumbs.scroll_into_view(row);
            };
            let go = move |n: u32| {
                spied.set(None);
                page.set(n);
                jump(n);
            };
            // The first page shown, if not the first, is where the view starts.
            if let Some(start) = page.get_untracked()
                && gui::untrack(|| numbers.with(|n| n.first() != Some(&start)))
            {
                gui::component::on_mounted(move || jump(start));
            }
            let _on_page = gui::watch(
                move || shown_page.get(),
                move |p, _| {
                    if spied.get_untracked() != Some(*p) {
                        jump(*p);
                    }
                },
            );
            let _on_span = gui::watch(
                move || {
                    data.with(|p| {
                        let id = p.active_span.clone()?;
                        p.spans.iter().find(|s| s.id == id).map(|s| (s.id.clone(), s.page))
                    })
                },
                move |span, _| {
                    if let Some((_, n)) = span {
                        go(*n);
                    }
                },
            );
            // An active span given at mount opens its page too (the watch above skips the first value).
            let initial = gui::untrack(|| {
                data.with(|p| {
                    let id = p.active_span.clone()?;
                    p.spans.iter().find(|s| s.id == id).map(|s| s.page)
                })
            });
            if let Some(n) = initial
                && gui::untrack(|| shown_page.get()) != n
            {
                gui::component::on_mounted(move || go(n));
            }
            let _on_found = gui::watch(
                move || current.get(),
                move |m, _| {
                    if let Some(m) = m {
                        go(m.page);
                    }
                },
            );
            // Zoom keeps the reading position: the current page stays at the top.
            let _on_zoom = gui::watch(move || scale.get(), move |_, _| jump(shown_page.get_untracked()));
            // Scrolling by hand: the page under the line a third down the view becomes the current page.
            let _spy = gui::watch(
                move || {
                    let a = list.anchor();
                    (a.row, a.offset)
                },
                move |(row, offset), _| {
                    if jumped.get_untracked() == Some(*row) && offset.abs() < 1.0 {
                        return;
                    }
                    jumped.set(None);
                    let line = list.view_top() + f64::from(list.viewport_height()) / 3.0;
                    let len = list.len();
                    let mut at = *row;
                    while at.saturating_add(1) < len && list.offset_of(at.saturating_add(1)) <= line {
                        at = at.saturating_add(1);
                    }
                    let p = numbers.with_untracked(|all| all.get(usize::try_from(at).unwrap_or(usize::MAX)).copied());
                    if let Some(p) = p
                        && page.get_untracked() != Some(p)
                    {
                        spied.set(Some(p));
                        page.set(p);
                        thumbs.scroll_into_view(at);
                    }
                },
            );
            let step_page = move |by: i32| {
                let now = shown_page.get_untracked();
                let next = numbers.with_untracked(|all| {
                    if by < 0 {
                        all.iter().rev().find(|n| **n < now).copied()
                    } else {
                        all.iter().find(|n| **n > now).copied()
                    }
                });
                if let Some(n) = next {
                    go(n);
                }
            };
            let find_focus = FocusHandle::new();
            let sidebar = Signal::new(true);
            let side = Signal::new(Side::Pages);
            let body = move || {
                data.with(|p| {
                    if p.loading {
                        Body::Loading
                    } else if p.error.is_some() {
                        Body::Failed
                    } else if p.document.pages.is_empty() {
                        Body::Empty
                    } else {
                        Body::Pages
                    }
                })
            };
            // Pages that arrive after mount (loading, an error retried) open on the current page.
            let _on_body = gui::watch(body, move |b, _| {
                if *b == Body::Pages {
                    jump(shown_page.get_untracked());
                }
            });
            let on_span_click = self.on_span_click;
            let on_retry = self.on_retry;
            let header = header(
                shared,
                HeaderParts {
                    query,
                    at,
                    found,
                    find_focus,
                    sidebar,
                    shown_page,
                    count,
                    zoom,
                    step_page,
                },
            );
            let pages_view = div()
                .named("pdf-viewer-pages")
                .role(Role::Region)
                .aria_label("Pages")
                .focusable()
                .flex_grow(1.0)
                .min_width(0.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .background(move || c.get().bg_subtle)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (view_w.get_untracked() - b.width).abs() > 0.5 {
                        view_w.set(b.width);
                    }
                })
                .on_key_down(move |ev: &KeyEvent| {
                    let by = match &ev.key {
                        Key::Named(NamedKey::PageDown) => {
                            step_page(1);
                            return true;
                        }
                        Key::Named(NamedKey::PageUp) => {
                            step_page(-1);
                            return true;
                        }
                        Key::Named(NamedKey::ArrowDown) => 40.0,
                        Key::Named(NamedKey::ArrowUp) => -40.0,
                        _ => return false,
                    };
                    let a = list.anchor();
                    list.scroll_to(Anchor::default().row(a.row).offset(a.offset + by));
                    true
                })
                .child(dynamic_view(body, move |b: &Body| match b {
                    Body::Loading => col(16.0)
                        .named("pdf-viewer-loading")
                        .align_items(Align::Center)
                        .padding(16.0)
                        .role(Role::Status)
                        .aria_label("Opening the document")
                        .children([0, 1].map(|_| shadcn::skeleton().width(360.0).height(460.0)))
                        .into_element(),
                    Body::Failed => {
                        let on_retry = on_retry.clone();
                        col(12.0)
                            .named("pdf-viewer-error")
                            .align_items(Align::Center)
                            .padding(40.0)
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
                                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                            .text_size(13.0),
                                    ),
                            )
                            .child(show(
                                {
                                    let can = on_retry.is_some();
                                    move || can
                                },
                                move || {
                                    let on_retry = on_retry.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("pdf-viewer-retry")
                                        .child(text("Try again"))
                                        .on_click(move |_| {
                                            if let Some(f) = &on_retry {
                                                let _called = f.call(());
                                            }
                                        })
                                },
                            ))
                            .into_element()
                    }
                    Body::Empty => text("This document has no pages.")
                        .named("pdf-viewer-empty")
                        .align_self(Align::Center)
                        .padding(40.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .into_element(),
                    Body::Pages => {
                        let on_span_click = on_span_click.clone();
                        virtual_each(
                            &list,
                            move || u64::try_from(count.get()).unwrap_or(0),
                            move |i| {
                                numbers.with(|n| {
                                    n.get(usize::try_from(i).unwrap_or(usize::MAX))
                                        .map_or(i, |x| u64::from(*x))
                                })
                            },
                            move |r: ListRow| {
                                let number = u32::try_from(r.key()).unwrap_or(0);
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .align_items(Align::Center)
                                    .padding_x(16.0)
                                    .padding_y(SHEET_GAP / 2.0)
                                    .child(sheet(shared, number, on_span_click.clone()))
                            },
                        )
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .into_element()
                    }
                }));
            col(0.0)
                .named("pdf-viewer")
                .height(pct(100.0))
                .min_height(0.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .text_color(move || c.get().fg)
                .on_key_down(move |ev: &KeyEvent| {
                    if ev.modifiers.primary() && matches!(&ev.key, Key::Character(k) if k.eq_ignore_ascii_case("f")) {
                        find_focus.focus();
                        return true;
                    }
                    false
                })
                .child(header)
                .child(
                    row(0.0)
                        .align_items(Align::Stretch)
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .child(show(
                            move || sidebar.get() && body() == Body::Pages,
                            move || side_panel(shared, side, shown_page, marks, thumbs, go),
                        ))
                        .child(pages_view),
                )
        })
        .into_element()
    }
}

#[derive(Clone, Copy)]
struct HeaderParts<S: Fn(i32) + Copy + 'static> {
    query: Signal<String>,
    at: Signal<usize>,
    found: Computed<Vec<PdfMatch>>,
    find_focus: FocusHandle,
    sidebar: Signal<bool>,
    shown_page: Computed<u32>,
    count: Computed<usize>,
    zoom: once::UseModel<PdfZoom>,
    step_page: S,
}

fn icon_button(c: ChatcnHandle, name: &'static str, glyph: Icon, label: impl Fn() -> String + 'static) -> Div {
    let i = Interaction::new();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .size(28.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.sm)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .text_color(move || c.get().fg_muted)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(icon(glyph).size(14.0).aria_hidden(true))
}

/// A press by pointer or by Enter or Space.
fn pressed(el: Div, f: impl Fn() + Clone + 'static) -> Div {
    let g = f.clone();
    el.on_click(move |_| f()).on_key_down(move |ev: &KeyEvent| {
        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
            g();
            return true;
        }
        false
    })
}

fn header<S: Fn(i32) + Copy + 'static>(shared: Shared, h: HeaderParts<S>) -> Div {
    let Shared { c, data, .. } = shared;
    let HeaderParts {
        query,
        at,
        found,
        find_focus,
        sidebar,
        shown_page,
        count,
        zoom,
        step_page,
    } = h;
    let next = move |by: i32| {
        let n = found.with_untracked(Vec::len);
        if n == 0 {
            return;
        }
        at.update(|i| {
            let now = i.checked_rem(n).unwrap_or(0);
            *i = if by < 0 {
                now.checked_sub(1).unwrap_or(n.saturating_sub(1))
            } else {
                now.saturating_add(1).checked_rem(n).unwrap_or(0)
            };
        });
    };
    let set_zoom = move |by: i32| {
        let now = match zoom.get_untracked().unwrap_or_default() {
            PdfZoom::Scale(z) => z,
            PdfZoom::Fit => 1.0,
        };
        let to = if by < 0 {
            STEPS.iter().rev().find(|s| **s < now - 0.001).copied()
        } else {
            STEPS.iter().find(|s| **s > now + 0.001).copied()
        };
        if let Some(to) = to {
            zoom.set(PdfZoom::Scale(to));
        }
    };
    row(8.0)
        .padding_x(12.0)
        .height(48.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(pressed(
            icon_button(c, "pdf-viewer-sidebar", Icon::PanelLeft, move || {
                if sidebar.get() {
                    "Hide thumbnails".into()
                } else {
                    "Show thumbnails".into()
                }
            })
            .aria_pressed(move || Some(sidebar.get())),
            move || sidebar.update(|s| *s = !*s),
        ))
        .child(
            col(0.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.document.title.clone()))
                        .text_size(13.0)
                        .font_weight(600)
                        .truncate(true),
                )
                .child(
                    text_bound(move || data.with(|p| p.document.filename.clone().unwrap_or_default()))
                        .text_size(11.0)
                        .truncate(true)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            row(6.0)
                .width(224.0)
                .padding_x(8.0)
                .height(30.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().fill)
                .child(
                    icon(Icon::Search)
                        .size(14.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    shadcn::input()
                        .model(query)
                        .named("pdf-viewer-find")
                        .placeholder("Find in document")
                        .map(move |input| {
                            input
                                .track_focus(find_focus)
                                .aria_label("Find in document")
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .on_key_down(move |ev: &KeyEvent| {
                                    if ev.is(NamedKey::Enter) {
                                        next(if ev.modifiers.shift { -1 } else { 1 });
                                        true
                                    } else if ev.is(NamedKey::Escape) {
                                        query.set(String::new());
                                        at.set(0);
                                        true
                                    } else {
                                        false
                                    }
                                })
                        }),
                )
                .child(
                    text_bound(move || {
                        let n = found.with(Vec::len);
                        if query.with(|q| q.trim().is_empty()) {
                            String::new()
                        } else if n == 0 {
                            "No results".into()
                        } else {
                            format!("{} of {n}", at.get().checked_rem(n).unwrap_or(0).saturating_add(1))
                        }
                    })
                    .named("pdf-viewer-results")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .nowrap(true)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(pressed(
            icon_button(c, "pdf-viewer-previous", Icon::ChevronUp, || "Previous result".into()),
            move || next(-1),
        ))
        .child(pressed(
            icon_button(c, "pdf-viewer-next", Icon::ChevronDown, || "Next result".into()),
            move || next(1),
        ))
        .child(
            text_bound(move || format!("Page {} of {}", shown_page.get(), count.get()))
                .named("pdf-viewer-page")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .nowrap(true)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(pressed(
            icon_button(c, "pdf-viewer-page-previous", Icon::ArrowUp, || "Previous page".into()),
            move || step_page(-1),
        ))
        .child(pressed(
            icon_button(c, "pdf-viewer-page-next", Icon::ArrowDown, || "Next page".into()),
            move || step_page(1),
        ))
        .child(pressed(
            icon_button(c, "pdf-viewer-zoom-out", Icon::Minus, || "Zoom out".into()),
            move || set_zoom(-1),
        ))
        .child(pressed(
            div()
                .named("pdf-viewer-zoom")
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(format!("Zoom: {}", zoom.get().unwrap_or_default().label())))
                .padding_x(8.0)
                .text_size(12.0)
                .cursor(Cursor::Pointer)
                .child(text_bound(move || zoom.get().unwrap_or_default().label()).aria_hidden(true)),
            move || {
                zoom.set(match zoom.get_untracked().unwrap_or_default() {
                    PdfZoom::Fit => PdfZoom::Scale(1.0),
                    PdfZoom::Scale(_) => PdfZoom::Fit,
                });
            },
        ))
        .child(pressed(
            icon_button(c, "pdf-viewer-zoom-in", Icon::Plus, || "Zoom in".into()),
            move || set_zoom(1),
        ))
}

/// The marks on page `number`: cited spans and highlights.
fn marks_on(p: &PdfViewerProps, highlights: &[PdfHighlight], number: u32) -> usize {
    let spans = p.spans.iter().filter(|s| s.page == number).count();
    spans.saturating_add(highlights.iter().filter(|h| h.page == number).count())
}

fn side_panel(
    shared: Shared,
    side: Signal<Side>,
    shown_page: Computed<u32>,
    marks: once::UseModel<Vec<PdfHighlight>>,
    thumbs: ListState,
    go: impl Fn(u32) + Copy + 'static,
) -> Div {
    let Shared {
        c, data, highlights, ..
    } = shared;
    let tab = move |which: Side, name: &'static str| {
        pressed(
            div()
                .named(name)
                .role(Role::Tab)
                .focusable()
                .aria_selected(move || Some(side.get() == which))
                .padding_x(8.0)
                .height(24.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(move || c.get().radius.sm)
                .text_size(12.0)
                .font_weight(500)
                .cursor(Cursor::Pointer)
                .background(move || (side.get() == which).then(|| c.get().fill))
                .text_color(move || {
                    if side.get() == which {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .child(text_bound(move || match which {
                    Side::Pages => "Pages".to_owned(),
                    Side::Highlights => format!("Highlights {}", highlights.with(Vec::len)),
                })),
            move || side.set(which),
        )
    };
    col(8.0)
        .named("pdf-viewer-side")
        .width(160.0)
        .flex_shrink(0.0)
        .padding(8.0)
        .border_right(1.0)
        .border_color(move || c.get().border)
        .min_height(0.0)
        .overflow(Overflow::Hidden)
        .child(
            row(4.0)
                .role(Role::TabList)
                .child(tab(Side::Pages, "pdf-viewer-tab-pages"))
                .child(tab(Side::Highlights, "pdf-viewer-tab-highlights")),
        )
        .child(dynamic_view(
            move || side.get(),
            move |s: &Side| match s {
                Side::Pages => virtual_each(
                    &thumbs,
                    move || data.with(|p| u64::try_from(p.document.pages.len()).unwrap_or(0)),
                    move |i| {
                        data.with(|p| {
                            p.document
                                .pages
                                .get(usize::try_from(i).unwrap_or(usize::MAX))
                                .map_or(i, |x| u64::from(x.number))
                        })
                    },
                    move |r: ListRow| {
                        let number = u32::try_from(r.key()).unwrap_or(0);
                        let i = Interaction::new();
                        let current = move || shown_page.get() == number;
                        let count = move || data.with(|p| highlights.with(|h| marks_on(p, h, number)));
                        col(4.0)
                            .align_items(Align::Center)
                            .padding_y(5.0)
                            .child(pressed(
                                div()
                                    .named("pdf-viewer-thumb")
                                    .interaction(i)
                                    .role(Role::Button)
                                    .focusable()
                                    .aria_current(move || current().then_some(gui::AriaCurrent::Page))
                                    .aria_label(move || {
                                        let n = count();
                                        Some(match n {
                                            0 => format!("Page {number}"),
                                            1 => format!("Page {number}, 1 mark"),
                                            _ => format!("Page {number}, {n} marks"),
                                        })
                                    })
                                    .position(Position::Relative)
                                    .width(92.0)
                                    .height(120.0)
                                    .padding(8.0)
                                    .radius(move || c.get().radius.sm)
                                    .border(move || if current() { 2.0 } else { 1.0 })
                                    .border_color(move || if current() { c.get().fg } else { c.get().border })
                                    .background(move || c.get().bg_subtle)
                                    .cursor(Cursor::Pointer)
                                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .child(col(3.0).aria_hidden(true).children([0.8_f32, 0.6, 0.9, 0.7, 0.85].map(
                                        |w| {
                                            div()
                                                .height(2.0)
                                                .width(pct(w * 100.0))
                                                .background(move || c.get().fill_active)
                                        },
                                    )))
                                    .child(show(
                                        move || count() > 0,
                                        move || {
                                            text_bound(move || count().to_string())
                                                .aria_hidden(true)
                                                .position(Position::Absolute)
                                                .top(-6.0)
                                                .right(-6.0)
                                                .size(16.0)
                                                .radius(8.0)
                                                .text_size(10.0)
                                                .text_align(TextAlign::Center)
                                                .background(move || c.get().primary)
                                                .text_color(move || c.get().primary_fg)
                                        },
                                    )),
                                move || go(number),
                            ))
                            .child(
                                text(number.to_string())
                                    .aria_hidden(true)
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                    },
                )
                .flex_grow(1.0)
                .min_height(0.0)
                .into_element(),
                Side::Highlights => col(6.0)
                    .flex_grow(1.0)
                    .min_height(0.0)
                    .overflow(Overflow::Scroll)
                    .child(show(
                        move || highlights.with(Vec::is_empty),
                        move || {
                            text("No highlights yet.")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    ))
                    .child(each(
                        move || highlights.get(),
                        |h| h.id.clone(),
                        move |h| {
                            let id = h.key();
                            row(4.0)
                                .named("pdf-viewer-highlight")
                                .align_items(Align::Start)
                                .child(pressed(
                                    col(2.0)
                                        .role(Role::Button)
                                        .focusable()
                                        .aria_label(move || {
                                            Some(h.with_item(|h| format!("{}, page {}", h.quote, h.page)))
                                        })
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .cursor(Cursor::Pointer)
                                        .child(text_bound(move || h.with_item(|h| h.quote.clone())).text_size(12.0))
                                        .child(
                                            text_bound(move || h.with_item(|h| format!("p. {}", h.page)))
                                                .text_size(11.0)
                                                .text_color(move || c.get().fg_muted),
                                        ),
                                    move || go(h.with_item(|h| h.page)),
                                ))
                                .child(pressed(
                                    icon_button(c, "pdf-viewer-unhighlight", Icon::X, move || {
                                        h.with_item(|h| format!("Remove highlight {}", h.quote))
                                    }),
                                    move || {
                                        let id = id.clone();
                                        marks.update(|all| all.retain(|x| x.id != id));
                                    },
                                ))
                        },
                    ))
                    .into_element(),
            },
        ))
}

/// Page `number`'s sheet: a row of the windowed page list, reading its page from the live props by number.
fn sheet(shared: Shared, number: u32, on_span_click: Option<Callback<String>>) -> Div {
    let Shared {
        c,
        data,
        highlights,
        found,
        current,
        scale,
    } = shared;
    let page = Computed::new(move || data.with(|p| p.document.pages.iter().find(|x| x.number == number).cloned()));
    let em = move || EM * scale.get();
    let width = move || PAGE_EM * em();
    let image = Computed::new(move || page.with(|p| p.as_ref().and_then(|p| p.image.clone())));
    let rect_spans = Computed::new(move || {
        data.with(|p| {
            p.spans
                .iter()
                .filter(|s| s.page == number && !s.rects.is_empty())
                .flat_map(|s| s.rects.iter().enumerate().map(|(i, r)| ((s.id.clone(), i), *r)))
                .collect::<Vec<_>>()
        })
    });
    col(0.0)
        .named("pdf-viewer-sheet")
        .role(Role::Group)
        .aria_label(format!("Page {number}"))
        .position(Position::Relative)
        .flex_shrink(0.0)
        .width(width)
        .min_height(move || width() * 1.294)
        .padding_x(move || MARGIN_EM * em())
        .padding_y(move || 3.0 * em())
        .gap(move || 0.9 * em())
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || image.with(Option::is_some),
            move || {
                text_bound(move || image.with(|i| i.as_ref().map(|i| i.alt.clone())).unwrap_or_default())
                    .named("pdf-viewer-image")
                    .role(Role::Image)
                    .text_size(em)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(each(
            move || {
                page.with(|p| {
                    p.as_ref()
                        .map(|p| p.blocks.iter().cloned().enumerate().collect::<Vec<_>>())
                        .unwrap_or_default()
                })
            },
            |(i, _)| *i,
            move |block| {
                let index = block.key();
                let kind = move || block.with_item(|(_, b)| b.kind);
                let marks = Computed::new(move || {
                    let text = block.with_item(|(_, b)| b.text.clone());
                    let mut all = Vec::new();
                    data.with(|p| {
                        for s in p.spans.iter().filter(|s| s.page == number) {
                            if let Some(q) = &s.quote {
                                let kind = if p.active_span.as_deref() == Some(s.id.as_str()) {
                                    MarkKind::Active
                                } else {
                                    MarkKind::Span
                                };
                                all.extend(pdf_find_all(&text, q).into_iter().take(1).map(|r| (r, kind)));
                            }
                        }
                    });
                    highlights.with(|hs| {
                        for h in hs.iter().filter(|h| h.page == number) {
                            all.extend(
                                pdf_find_all(&text, &h.quote)
                                    .into_iter()
                                    .take(1)
                                    .map(|r| (r, MarkKind::Highlight)),
                            );
                        }
                    });
                    let now = current.get();
                    found.with(|f| {
                        for m in f.iter().filter(|m| m.page == number && m.block == index) {
                            let kind = if Some(*m) == now {
                                MarkKind::Current
                            } else {
                                MarkKind::Found
                            };
                            all.push((m.range, kind));
                        }
                    });
                    marks_of(all)
                });
                let active = move || marks.with(|m| m.iter().any(|(_, k)| *k == MarkKind::Active));
                let cited = Computed::new(move || {
                    let text = block.with_item(|(_, b)| b.text.clone());
                    data.with(|p| {
                        p.spans
                            .iter()
                            .find(|s| {
                                s.page == number && s.quote.as_ref().is_some_and(|q| !pdf_find_all(&text, q).is_empty())
                            })
                            .map(|s| s.id.clone())
                    })
                });
                let click = on_span_click.clone();
                row(0.0)
                    .gap(move || 0.6 * em())
                    .align_items(Align::Start)
                    .padding_left(move || {
                        if kind() == PdfBlockKind::ListItem {
                            1.2 * em()
                        } else {
                            0.0
                        }
                    })
                    .margin_top(move || {
                        if kind() == PdfBlockKind::Heading {
                            0.8 * em()
                        } else {
                            0.0
                        }
                    })
                    .child(show(
                        move || kind() == PdfBlockKind::ListItem,
                        move || text("•").aria_hidden(true).text_size(em),
                    ))
                    .child(
                        text_spans(move || {
                            let t = c.get();
                            block.with_item(|(_, b)| marks.with(|m| spans_for(&t, &b.text, m)))
                        })
                        .named("pdf-viewer-block")
                        .role(move || {
                            if active() {
                                Role::Mark
                            } else if kind() == PdfBlockKind::Heading {
                                Role::Heading
                            } else {
                                Role::Paragraph
                            }
                        })
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_size(move || {
                            if kind() == PdfBlockKind::Heading {
                                1.25 * em()
                            } else {
                                em()
                            }
                        })
                        .line_height(move || {
                            LineHeight::Px(if kind() == PdfBlockKind::Heading { 1.6 } else { 1.65 } * em())
                        })
                        .font_weight(move || if kind() == PdfBlockKind::Heading { 600 } else { 400 })
                        .text_color(move || {
                            if kind() == PdfBlockKind::Heading || active() {
                                c.get().fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .cursor(move || {
                            if cited.with(Option::is_some) && click.is_some() {
                                Cursor::Pointer
                            } else {
                                Cursor::Default
                            }
                        })
                        .on_click({
                            let click = on_span_click.clone();
                            move |_| {
                                if let (Some(f), Some(id)) = (&click, cited.get_untracked()) {
                                    let _called = f.call(id);
                                }
                            }
                        }),
                    )
            },
        ))
        .child(each(
            move || rect_spans.get(),
            |(key, _)| key.clone(),
            move |r| {
                let id = r.key().0;
                let active = move || data.with(|p| p.active_span.as_deref() == Some(id.as_str()));
                let at = move |f: fn(&PdfRect) -> u16| r.with_item(|(_, rect)| fl(usize::from(f(rect))) / 1000.0);
                div()
                    .named("pdf-viewer-rect")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(move || at(|r| r.x) * width())
                    .top(move || at(|r| r.y) * width() * 1.294)
                    .width(move || at(|r| r.w) * width())
                    .height(move || at(|r| r.h) * width() * 1.294)
                    .border_bottom(2.0)
                    .border_color(move || c.get().accent)
                    .background(move || c.get().accent.opacity(if active() { 0.35 } else { 0.18 }))
            },
        ))
}
