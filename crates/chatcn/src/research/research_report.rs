//! Research report: a long report built for reading. Prose at a 68-character measure, a contents list that follows the
//! section being read, inline citations that preview their source and jump to it, and export as Markdown.
//!
//! Blocks are data ([`ReportBlock`]), so the same content renders, counts its reading time and exports
//! ([`research_report_to_markdown`]). Inline text supports `[1]` and `[1, 3]` citations, `**bold**`, `*italic*`,
//! `` `code` `` and `[links](url)`.
//!
//! The contents is a navigation list, shown when the report is at least 768 px wide; the section being read has
//! `aria-current="location"` and changes colour over 150 ms. Enter or a click on an entry jumps to the section and
//! focuses its heading, so a reader continues from there (gui scrolls in one step: there is no smooth programmatic
//! scroll, filed). Each citation is a link named "Source 3: title"; Enter on it jumps to the numbered source, which
//! keeps a fill for 1.6 s. Copy as Markdown keeps its label and says Copied in a live region. While `streaming`, the
//! last block carries a caret, new blocks fade in over 150 ms as wholes (words never animate) and export waits.
//! Download shows only with `on_download`: gui has no file saving of its own (filed).

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    AriaCurrent, Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, ScrollHandle, Signal, Text, div,
    icon, span, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::{CitationProps, CitationSource, CitationVariant, citation};
use crate::content::domain_of;
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::research::parts::{Latest, announcer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A source the report cites; citation `[n]` is the n-th, from 1.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ReportSource {
    /// Its title.
    pub title: String,
    /// Its address.
    pub url: String,
    /// A passage from it, for the citation's card.
    pub snippet: Option<String>,
    /// The words that support the claim, highlighted in the snippet.
    pub quote: Option<String>,
}

impl ReportSource {
    setters!(title: String, url: String, snippet: Option<String>, quote: Option<String>);

    /// Source `title` at `url`.
    #[must_use]
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
            ..Self::default()
        }
    }
}

/// A block of a section.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ReportBlock {
    /// A paragraph of inline text.
    Paragraph(String),
    /// A bulleted or numbered list.
    List {
        /// Numbered.
        ordered: bool,
        /// Its items, inline text each.
        items: Vec<String>,
    },
    /// A quotation.
    Quote(String),
    /// A table.
    Table {
        /// The header row.
        head: Vec<String>,
        /// The body rows.
        rows: Vec<Vec<String>>,
    },
    /// A subheading.
    H3(String),
}

impl From<&str> for ReportBlock {
    fn from(s: &str) -> Self {
        Self::Paragraph(s.to_owned())
    }
}

impl ReportBlock {
    /// Its inline texts, in order.
    fn texts(&self) -> Vec<&str> {
        match self {
            Self::Paragraph(s) | Self::Quote(s) | Self::H3(s) => vec![s.as_str()],
            Self::List { items, .. } => items.iter().map(String::as_str).collect(),
            Self::Table { head, rows } => head.iter().chain(rows.iter().flatten()).map(String::as_str).collect(),
        }
    }
}

/// A section: an id, a title (its heading and contents entry) and blocks.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ReportSection {
    /// Its id, stable while it streams.
    pub id: String,
    /// Its heading.
    pub title: String,
    /// Its blocks.
    pub blocks: Vec<ReportBlock>,
}

impl ReportSection {
    /// Section `id` titled `title` holding `blocks`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, blocks: Vec<ReportBlock>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            blocks,
        }
    }
}

/// Prose size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReportDensity {
    /// 15 px on 24.
    Default,
    /// 16 px on 26.
    #[default]
    Comfortable,
}

/// What a research report shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ResearchReportProps {
    /// Its title.
    pub title: String,
    /// One or two sentences under the title.
    pub dek: Option<String>,
    /// Its sections.
    pub sections: Vec<ReportSection>,
    /// The sources citations number into, from 1.
    pub sources: Vec<ReportSource>,
    /// The date in the meta line.
    pub date: Option<String>,
    /// How many sources were read: "11 sources cited of 64 read".
    pub sources_read: Option<u64>,
    /// Still being written: a caret on the last block, and export waits.
    pub streaming: bool,
    /// Prose size.
    pub density: ReportDensity,
    /// The contents list, when the report is at least 768 px wide. On by default.
    pub toc: bool,
    /// The download's name; the title as a slug by default.
    pub filename: Option<String>,
    /// Copy as Markdown: replaces the built-in copy.
    pub on_copy_markdown: Option<Callback<String>>,
    /// Download: `(filename, markdown)`. Without it there is no Download button.
    pub on_download: Option<Callback<(String, String)>>,
    /// A source or link opened: its url.
    pub on_open: Option<Callback<String>>,
}

impl Default for ResearchReportProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            dek: None,
            sections: Vec::new(),
            sources: Vec::new(),
            date: None,
            sources_read: None,
            streaming: false,
            density: ReportDensity::default(),
            toc: true,
            filename: None,
            on_copy_markdown: None,
            on_download: None,
            on_open: None,
        }
    }
}

impl ResearchReportProps {
    setters!(
        title: String,
        dek: Option<String>,
        sections: Vec<ReportSection>,
        sources: Vec<ReportSource>,
        date: Option<String>,
        sources_read: Option<u64>,
        streaming: bool,
        density: ReportDensity,
        toc: bool,
        filename: Option<String>,
    );

    /// A report titled `title` with `sections`.
    #[must_use]
    pub fn new(title: impl Into<String>, sections: Vec<ReportSection>) -> Self {
        Self {
            title: title.into(),
            sections,
            ..Self::default()
        }
    }

    /// Set [`on_copy_markdown`](Self::on_copy_markdown).
    #[must_use]
    pub fn on_copy_markdown(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_copy_markdown = Some(Callback::new(f));
        self
    }

    /// Set [`on_download`](Self::on_download): `f(filename, markdown)`.
    #[must_use]
    pub fn on_download(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_download = Some(Callback::new(move |(n, m)| f(n, m)));
        self
    }

    /// Set [`on_open`](Self::on_open).
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// The source numbers cited, each once, in order.
    #[must_use]
    pub fn cited(&self) -> Vec<usize> {
        let mut all: Vec<usize> = self
            .sections
            .iter()
            .flat_map(|s| s.blocks.iter())
            .flat_map(ReportBlock::texts)
            .flat_map(|t| {
                inline(t).into_iter().filter_map(|i| match i {
                    Inline::Cite(n) => Some(n),
                    _ => None,
                })
            })
            .flatten()
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Words in the title, dek and sections.
    #[must_use]
    pub fn word_count(&self) -> usize {
        let words = |t: &str| {
            inline(t)
                .iter()
                .map(|i| match i {
                    Inline::Text { s, .. } => s.split_whitespace().count(),
                    Inline::Link { label, .. } => label.split_whitespace().count(),
                    Inline::Cite(_) => 0,
                })
                .sum::<usize>()
        };
        let body: usize = self
            .sections
            .iter()
            .map(|s| {
                let blocks: usize = s.blocks.iter().flat_map(ReportBlock::texts).map(words).sum();
                words(&s.title).saturating_add(blocks)
            })
            .sum();
        words(&self.title)
            .saturating_add(self.dek.as_deref().map_or(0, words))
            .saturating_add(body)
    }

    /// Minutes to read at 230 words a minute, at least 1.
    #[must_use]
    pub fn minutes(&self) -> usize {
        self.word_count().div_ceil(230).max(1)
    }

    /// "3 min read · 11 sources cited of 64 read · Oct 21, 2026".
    #[must_use]
    pub fn meta(&self) -> String {
        let cited = self.cited().len();
        let mut parts = vec![format!("{} min read", self.minutes())];
        let noun = if cited == 1 { "source" } else { "sources" };
        parts.push(match self.sources_read {
            Some(read) => format!("{cited} {noun} cited of {read} read"),
            None => format!("{cited} {noun} cited"),
        });
        parts.extend(self.date.clone());
        parts.join(" \u{b7} ")
    }

    /// The download's name: `filename`, or the title as a slug, with `.md`.
    #[must_use]
    pub fn download_name(&self) -> String {
        let base = self.filename.clone().unwrap_or_else(|| report_slug(&self.title));
        if base.ends_with(".md") {
            base
        } else {
            format!("{base}.md")
        }
    }
}

/// `title` as a file name: lower case words joined by `-`; "report" when nothing is left.
#[must_use]
pub fn report_slug(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "report".to_owned()
    } else {
        words.join("-")
    }
}

/// The report as Markdown: title, dek, sections and their blocks, then the sources as a numbered list.
#[must_use]
pub fn research_report_to_markdown(p: &ResearchReportProps) -> String {
    let mut out = format!("# {}\n", p.title);
    if let Some(dek) = &p.dek {
        out.push_str(&format!("\n{dek}\n"));
    }
    for s in &p.sections {
        out.push_str(&format!("\n## {}\n", one_line(&s.title)));
        for b in &s.blocks {
            out.push('\n');
            match b {
                ReportBlock::Paragraph(t) => out.push_str(&format!("{}\n", md_lines(t, ""))),
                ReportBlock::H3(t) => out.push_str(&format!("### {}\n", one_line(t))),
                ReportBlock::Quote(t) => out.push_str(&format!("> {}\n", md_lines(t, "> "))),
                ReportBlock::List { ordered, items } => {
                    for (i, item) in (1_usize..).zip(items) {
                        let mark = if *ordered { format!("{i}.") } else { "-".to_owned() };
                        let indent = " ".repeat(mark.len().saturating_add(1));
                        out.push_str(&format!("{mark} {}\n", md_lines(item, &indent)));
                    }
                }
                ReportBlock::Table { head, rows } => {
                    let line = |cells: &[String]| {
                        let cells: Vec<String> = cells.iter().map(|c| md_cell(c)).collect();
                        format!("| {} |\n", cells.join(" | "))
                    };
                    out.push_str(&line(head));
                    out.push_str(&format!("|{}\n", " --- |".repeat(head.len().max(1))));
                    for r in rows {
                        out.push_str(&line(r));
                    }
                }
            }
        }
    }
    if !p.sources.is_empty() {
        out.push_str("\n## Sources\n\n");
        for (i, s) in p.sources.iter().enumerate() {
            let title = one_line(&s.title).replace('[', "\\[").replace(']', "\\]");
            out.push_str(&format!("{}. [{title}]({})\n", i.saturating_add(1), s.url));
        }
    }
    out
}

/// A heading's text on one line.
fn one_line(t: &str) -> String {
    t.split('\n').map(str::trim).collect::<Vec<_>>().join(" ")
}

/// Text that stays one block: each line break is a hard break (`\` at the end of the line), the next line starts with
/// `prefix` (the quote or list indent), and a line that would open another block (`#`, `>`, `|`, `- `, `1. `) has
/// its marker escaped.
fn md_lines(t: &str, prefix: &str) -> String {
    let lines: Vec<String> = t.split('\n').map(escape_lead).collect();
    lines.join(&format!("\\\n{prefix}"))
}

fn escape_lead(line: &str) -> String {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let numbered = digits > 0
        && line
            .get(digits..)
            .is_some_and(|r| r.starts_with(". ") || r.starts_with(") "));
    if numbered {
        // `1\. ` (a backslash escapes punctuation, not a digit).
        let (n, rest) = line.split_at(digits);
        return format!("{n}\\{rest}");
    }
    let marker =
        line.starts_with(['#', '>', '|']) || ["- ", "+ ", "* "].iter().any(|m| line.starts_with(m)) || line == "-";
    if marker { format!("\\{line}") } else { line.to_owned() }
}

/// A table cell: `|` escaped (`\|`, as GFM tables read it) and line breaks as `<br>`, so a cell never splits its row.
fn md_cell(c: &str) -> String {
    c.replace('|', "\\|").replace('\n', "<br>")
}

/// A piece of inline text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Inline {
    Text {
        s: String,
        bold: bool,
        italic: bool,
        code: bool,
    },
    Link {
        label: String,
        url: String,
    },
    Cite(Vec<usize>),
}

/// `[1]` or `[1, 3]` at the start of `s`: the numbers and the length taken.
fn cite_at(s: &str) -> Option<(Vec<usize>, usize)> {
    let close = s.find(']')?;
    let inner = s.get(1..close)?;
    let nums: Option<Vec<usize>> = inner.split(',').map(|n| n.trim().parse::<usize>().ok()).collect();
    nums.filter(|n| !n.is_empty() && n.iter().all(|&x| x > 0))
        .map(|n| (n, close.saturating_add(1)))
}

/// `[label](url)` at the start of `s`: label, url and the length taken.
fn link_at(s: &str) -> Option<(String, String, usize)> {
    let close = s.find("](")?;
    let label = s.get(1..close)?;
    let rest = s.get(close.saturating_add(2)..)?;
    let end = rest.find(')')?;
    let url = rest.get(..end)?;
    (!label.is_empty() && !url.contains(char::is_whitespace)).then(|| {
        (
            label.to_owned(),
            url.to_owned(),
            close.saturating_add(3).saturating_add(end),
        )
    })
}

/// Inline text parsed: citations, links, bold, italic and code.
fn inline(s: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut Vec<Inline>, bold: bool, italic: bool| {
        if !buf.is_empty() {
            out.push(Inline::Text {
                s: std::mem::take(buf),
                bold,
                italic,
                code: false,
            });
        }
    };
    let mut i = 0;
    while let Some(rest) = s.get(i..).filter(|r| !r.is_empty()) {
        let taken = if rest.starts_with("**") {
            flush(&mut buf, &mut out, bold, italic);
            bold = !bold;
            2
        } else if rest.starts_with('*') {
            flush(&mut buf, &mut out, bold, italic);
            italic = !italic;
            1
        } else if let Some(end) = rest
            .starts_with('`')
            .then(|| rest.get(1..).and_then(|r| r.find('`')))
            .flatten()
        {
            flush(&mut buf, &mut out, bold, italic);
            out.push(Inline::Text {
                s: rest.get(1..=end).unwrap_or_default().to_owned(),
                bold,
                italic,
                code: true,
            });
            end.saturating_add(2)
        } else if let Some((nums, len)) = rest.starts_with('[').then(|| cite_at(rest)).flatten() {
            // A citation hugs the word before it.
            let trimmed = buf.trim_end().len();
            buf.truncate(trimmed);
            flush(&mut buf, &mut out, bold, italic);
            out.push(Inline::Cite(nums));
            len
        } else if let Some((label, url, len)) = rest.starts_with('[').then(|| link_at(rest)).flatten() {
            flush(&mut buf, &mut out, bold, italic);
            out.push(Inline::Link { label, url });
            len
        } else {
            let ch = rest.chars().next().unwrap_or(' ');
            buf.push(ch);
            ch.len_utf8()
        };
        i = i.saturating_add(taken);
    }
    flush(&mut buf, &mut out, bold, italic);
    out
}

/// The report's shared state, `Copy`.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<ResearchReportProps>,
    latest: Latest<ResearchReportProps>,
    scroll: ScrollHandle,
    /// Each section's top in the content, by id.
    tops: Signal<Vec<(String, f32)>>,
    /// The source showing its fill after a jump (its number).
    lit: Signal<Option<usize>>,
    /// A heading or source asked to take focus: the next one mounted with this id takes it.
    focus_to: Signal<Option<String>>,
    /// The report's own scope, for timers that outlive the node whose handler starts them.
    home: gui::Scope,
}

const SOURCES: &str = "sources";

impl Cx {
    fn in_content(self, y: f32) -> f32 {
        self.scroll.layout().map_or(y, |l| y - l.bounds.y + l.offset.1)
    }

    /// Scroll to the section `id` and focus its heading.
    fn jump(self, id: &str) {
        if let Some(top) = self
            .tops
            .with_untracked(|t| t.iter().find(|(x, _)| x == id).map(|(_, y)| *y))
        {
            self.scroll.scroll_to((0.0, (top - 16.0).max(0.0)));
        }
        self.focus_to.set(Some(format!("section:{id}")));
    }

    /// Scroll to source `n` and light it for 1.6 s.
    fn jump_to_source(self, n: usize) {
        self.jump(SOURCES);
        self.focus_to.set(Some(format!("source:{n}")));
        self.lit.set(Some(n));
        let lit = self.lit;
        // One fill at a time: the timer clears only the fill it was set for; owned by the report, as the citation
        // that started it may be gone (streamed over) by then.
        let _ = self.home.run(|| {
            gui::clock::after(Duration::from_millis(1600), move || {
                if lit.is_alive() && lit.get_untracked() == Some(n) {
                    lit.set(None);
                }
            })
        });
    }

    fn open(self, url: String) {
        if let Some(f) = self.latest.now(|p| p.on_open.clone()) {
            let _ = f.call(url);
        }
    }
}

/// Take focus when `focus_to` names `key`: now if asked already, or when it is asked.
fn takes_focus(cx: Cx, key: String, focus: FocusHandle) {
    let take = move |want: &Option<String>| {
        if want.as_deref() == Some(key.as_str()) {
            cx.focus_to.set(None);
            focus.focus();
        }
    };
    let now = take.clone();
    let _ = gui::clock::after(Duration::ZERO, move || {
        if cx.focus_to.is_alive() {
            now(&cx.focus_to.get_untracked());
        }
    });
    let _ = gui::watch(move || cx.focus_to.get(), move |w, _| take(w));
}

/// A research report showing `props` (a value or a closure).
#[must_use]
pub fn research_report<M>(props: impl IntoValue<ResearchReportProps, M>) -> Element {
    let props: Value<ResearchReportProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let cx = Cx {
            c,
            data: Computed::new({
                let props = props.clone();
                move || crate::read(&props)
            }),
            latest: Latest::new(props),
            scroll: ScrollHandle::new(),
            tops: Signal::new(Vec::new()),
            lit: Signal::new(None),
            focus_to: Signal::new(None),
            home: gui::Scope::new(),
        };
        let data = cx.data;
        let wide = Signal::new(false);
        let toc = Computed::new(move || wide.get() && data.with(|p| p.toc && !p.sections.is_empty()));
        let article = div()
            .named("research-report-article")
            .role(Role::Article)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .width(pct(100.0))
            .max_width(664.0)
            .padding_x(24.0)
            .padding_y(40.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(masthead(cx))
            .child(each(
                move || data.with(|p| p.sections.clone()),
                |s: &ReportSection| s.id.clone(),
                move |row| section(cx, row),
            ))
            .child(show(move || data.with(|p| !p.sources.is_empty()), move || sources(cx)));
        div()
            .named("research-report")
            .flex_grow(1.0)
            .min_height(0.0)
            .display(Display::Flex)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .overflow(Overflow::Hidden)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                let w = b.width >= 768.0;
                if gui::untrack(|| wide.get()) != w {
                    wide.set(w);
                }
            })
            .child(show(move || toc.get(), move || contents(cx)))
            .child(
                div()
                    .named("research-report-scroll")
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .overflow(Overflow::Scroll)
                    .track_scroll(&cx.scroll)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Center)
                    .child(article),
            )
    })
    .into_element()
}

/// The section being read: the last whose top has passed the top of the view.
fn reading(cx: Cx) -> Option<String> {
    let y = cx.scroll.offset().1 + 48.0;
    cx.tops.with(|t| {
        let mut sorted = t.clone();
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
        sorted
            .iter()
            .take_while(|(_, top)| *top <= y)
            .last()
            .or_else(|| sorted.first())
            .map(|(id, _)| id.clone())
    })
}

/// The contents: one link per section and Sources; the one being read is current.
fn contents(cx: Cx) -> Div {
    let Cx { c, data, .. } = cx;
    let current = Computed::new(move || reading(cx));
    let entries = move || {
        data.with(|p| {
            let mut e: Vec<(String, String)> = p.sections.iter().map(|s| (s.id.clone(), s.title.clone())).collect();
            if !p.sources.is_empty() {
                e.push((SOURCES.to_owned(), "Sources".to_owned()));
            }
            e
        })
    };
    div()
        .named("research-report-contents")
        .role(Role::Navigation)
        .aria_label(Some("Contents".to_owned()))
        .width(200.0)
        .flex_shrink(0.0)
        .padding_left(40.0)
        .padding_top(46.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(
            text("Contents")
                .aria_hidden(true)
                .text_size(11.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .border_left(1.0)
                .border_color(move || c.get().border)
                .child(each(
                    entries,
                    |(id, _): &(String, String)| id.clone(),
                    move |row| {
                        let id = row.key();
                        let on = {
                            let id = id.clone();
                            move || current.with(|cur| cur.as_deref() == Some(id.as_str()))
                        };
                        let on2 = on.clone();
                        let on3 = on.clone();
                        let i = Interaction::new();
                        let (click_id, key_id) = (id.clone(), id);
                        div()
                            .role(Role::ListItem)
                            .margin_left(-1.0)
                            .border_left(1.0)
                            .border_color(move || if on() { c.get().fg } else { gui::Color::TRANSPARENT })
                            .child(
                                text_bound(move || row.with_item(|(_, t)| t.clone()))
                                    .named("research-report-contents-link")
                                    .role(Role::Link)
                                    .aria_current(move || on2().then_some(AriaCurrent::Location))
                                    .focusable()
                                    .interaction(i)
                                    .cursor(Cursor::Pointer)
                                    .padding_left(11.0)
                                    .padding_y(4.0)
                                    .text_size(12.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .text_color(move || {
                                        if on3() || i.hovered() {
                                            c.get().fg
                                        } else {
                                            c.get().fg_subtle
                                        }
                                    })
                                    .transition(Properties::COLORS)
                                    .duration_ms(150.0)
                                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_click(move |_| cx.jump(&click_id))
                                    .on_key_down(move |ev| {
                                        if ev.is(NamedKey::Enter) {
                                            cx.jump(&key_id);
                                            true
                                        } else {
                                            false
                                        }
                                    }),
                            )
                    },
                )),
        )
}

/// Title, dek, the meta line and export.
fn masthead(cx: Cx) -> Div {
    let Cx { c, data, latest, .. } = cx;
    let copier = use_copy();
    let copied = Signal::new(false);
    let markdown = move || latest.now(research_report_to_markdown);
    div()
        .named("research-report-masthead")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(
            text_bound(move || data.with(|p| p.title.clone()))
                .named("research-report-title")
                .role(Role::Heading)
                .text_size(30.0)
                .line_height(LineHeight::Px(38.0))
                .font_weight(600),
        )
        .child(show(
            move || data.with(|p| p.dek.is_some()),
            move || {
                text_bound(move || data.with(|p| p.dek.clone().unwrap_or_default()))
                    .named("research-report-dek")
                    .text_size(17.0)
                    .line_height(LineHeight::Px(26.0))
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .gap(8.0)
                .margin_top(14.0)
                .padding_y(10.0)
                .border_top(1.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    text_bound(move || data.with(ResearchReportProps::meta))
                        .named("research-report-meta")
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("research-report-copy")
                        .icon_start(icon(Icon::Copy))
                        .child("Copy as Markdown")
                        .disabled(move || data.with(|p| p.streaming))
                        .on_click(move |_| {
                            let md = markdown();
                            match latest.now(|p| p.on_copy_markdown.clone()) {
                                Some(f) => {
                                    let _ = f.call(md);
                                }
                                None => copier.copy(md),
                            }
                            copied.set(true);
                        }),
                )
                .child(show(
                    move || data.with(|p| p.on_download.is_some()),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("research-report-download")
                            .icon_start(icon(Icon::Download))
                            .child("Download")
                            .disabled(move || data.with(|p| p.streaming))
                            .on_click(move |_| {
                                let name = latest.now(ResearchReportProps::download_name);
                                if let Some(f) = latest.now(|p| p.on_download.clone()) {
                                    let _ = f.call((name, markdown()));
                                }
                            })
                    },
                )),
        )
        .child(announcer("research-report-announce", move || {
            (copier.copied() || (copied.get() && data.with(|p| p.on_copy_markdown.is_some())))
                .then(|| "Copied".to_owned())
        }))
}

/// Prose sizes: text size and line height.
fn prose(d: ReportDensity) -> (f32, f32) {
    match d {
        ReportDensity::Default => (15.0, 24.0),
        ReportDensity::Comfortable => (16.0, 26.0),
    }
}

/// A section: its heading (focusable, for a jump) and its blocks; new blocks fade in while it streams.
fn section(cx: Cx, row: gui::component::Row<ReportSection, String>) -> Div {
    let Cx { c, data, .. } = cx;
    let id = row.key();
    let head = FocusHandle::new();
    takes_focus(cx, format!("section:{id}"), head);
    let gone = id.clone();
    gui::on_cleanup(move || {
        if cx.tops.is_alive() {
            cx.tops.update(|t| t.retain(|(x, _)| *x != gone));
        }
    });
    let measured = id.clone();
    let last = move || {
        data.with(|p| {
            p.sections
                .last()
                .map(|s| (s.id.clone(), s.blocks.len().saturating_sub(1)))
                .filter(|_| p.streaming)
        })
    };
    let mine = id;
    div()
        .named("research-report-section")
        .role(Role::Region)
        .aria_label(move || Some(row.with_item(|s| s.title.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .margin_top(40.0)
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let y = gui::untrack(|| cx.in_content(b.y));
            let known = cx
                .tops
                .with_untracked(|t| t.iter().any(|(x, top)| *x == measured && (top - y).abs() < 0.5));
            if !known {
                cx.tops.update(|t| {
                    t.retain(|(x, _)| *x != measured);
                    t.push((measured.clone(), y));
                });
            }
        })
        .child(
            text_bound(move || row.with_item(|s| s.title.clone()))
                .named("research-report-heading")
                .role(Role::Heading)
                .track_focus(head)
                .tab_stop(|| false)
                .text_size(20.0)
                .line_height(LineHeight::Px(28.0))
                .font_weight(600),
        )
        .child(each(
            move || row.with_item(|s| s.blocks.iter().cloned().enumerate().collect::<Vec<_>>()),
            |(i, _): &(usize, ReportBlock)| *i,
            move |b| {
                let at = b.key();
                let streaming_now = gui::untrack(|| data.with(|p| p.streaming));
                let mine = mine.clone();
                let caret = move || last().is_some_and(|(s, i)| s == mine && i == at);
                let view = dynamic_view(
                    move || (b.with_item(|(_, blk)| blk.clone()), caret(), data.with(|p| p.density)),
                    move |(blk, caret, density): &(ReportBlock, bool, ReportDensity)| {
                        block(cx, blk, *caret, *density).into_element()
                    },
                );
                let wrap = div().named("research-report-block").child(view);
                // Only blocks that arrive while streaming fade in, as wholes.
                if streaming_now && !motion::reduced() {
                    wrap.animation(motion::fade_in(0.15))
                } else {
                    wrap
                }
            },
        ))
        .text_color(move || c.get().fg)
}

/// Inline text as spans and inline children: citations, links, bold, italic, code.
fn rich(cx: Cx, s: &str, caret: bool) -> Text {
    let c = cx.c;
    let t = gui::untrack(|| c.get());
    let sources = cx.latest.now(|p| p.sources.clone());
    let mut para = text("");
    for piece in inline(s) {
        para = match piece {
            Inline::Text { s, bold, italic, code } => {
                let mut sp = span(s);
                if bold {
                    sp = sp.font_weight(600);
                }
                if italic {
                    sp = sp.italic(true);
                }
                if code {
                    sp = sp
                        .font_family(c.mono())
                        .background(t.fill)
                        .radius(4.0)
                        .text_size(0.9 * 16.0);
                }
                para.span(sp)
            }
            Inline::Link { label, url } => {
                let i = Interaction::new();
                let (go, go_key) = (url.clone(), url);
                para.child(
                    text(label.clone())
                        .named("research-report-link")
                        .role(Role::Link)
                        .aria_label(Some(label))
                        .focusable()
                        .interaction(i)
                        .cursor(Cursor::Pointer)
                        .underline(true)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| cx.open(go.clone()))
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::Enter) {
                                cx.open(go_key.clone());
                                true
                            } else {
                                false
                            }
                        }),
                )
            }
            Inline::Cite(nums) => nums.into_iter().fold(para, |para, n| {
                let src = sources.get(n.saturating_sub(1)).cloned().unwrap_or_default();
                let source = CitationSource::new(src.url)
                    .title(Some(src.title))
                    .snippet(src.snippet)
                    .quote(src.quote);
                para.child(citation(
                    CitationProps::new(n, source)
                        .variant(CitationVariant::Superscript)
                        .on_open(move |_| cx.jump_to_source(n)),
                ))
            }),
        };
    }
    if caret {
        para = para.span(span("\u{258d}").text_color(t.fg_muted));
    }
    para
}

/// One block.
fn block(cx: Cx, b: &ReportBlock, caret: bool, density: ReportDensity) -> Div {
    let c = cx.c;
    let (size, line) = prose(density);
    let body = |s: &str, caret: bool| rich(cx, s, caret).text_size(size).line_height(LineHeight::Px(line));
    match b {
        ReportBlock::Paragraph(s) => div().role(Role::Paragraph).child(body(s, caret)),
        ReportBlock::H3(s) => div().child(
            rich(cx, s, caret)
                .role(Role::Heading)
                .text_size(17.0)
                .line_height(LineHeight::Px(24.0))
                .font_weight(600),
        ),
        ReportBlock::Quote(s) => div()
            .role(Role::Blockquote)
            .padding_left(16.0)
            .border_left(2.0)
            .border_color(move || c.get().border)
            .text_color(move || c.get().fg_muted)
            .child(body(s, caret)),
        ReportBlock::List { ordered, items } => {
            let n = items.len();
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .children((1_usize..).zip(items).map(|(i, item)| {
                    let mark = if *ordered {
                        format!("{i}.")
                    } else {
                        "\u{2022}".to_owned()
                    };
                    div()
                        .role(Role::ListItem)
                        .display(Display::Flex)
                        .gap(10.0)
                        .child(
                            text(mark)
                                .aria_hidden(true)
                                .width(18.0)
                                .flex_shrink(0.0)
                                .text_align(TextAlign::Right)
                                .text_size(size)
                                .line_height(LineHeight::Px(line))
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(body(item, caret && i == n).flex_grow(1.0).min_width(0.0))
                }))
        }
        ReportBlock::Table { head, rows } => {
            let cols = head.len().max(1);
            let cell = |s: &str, header: bool| {
                let t = rich(cx, s, false).text_size(13.0).line_height(LineHeight::Px(20.0));
                let t = if header { t.font_weight(600) } else { t };
                div()
                    .role(if header { Role::ColumnHeader } else { Role::Cell })
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(0.0)
                    .padding_x(10.0)
                    .padding_y(8.0)
                    .child(t)
            };
            let line = move |cells: &[String], header: bool| {
                div()
                    .role(Role::Row)
                    .display(Display::Flex)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .children((0..cols).map(|i| cell(cells.get(i).map_or("", String::as_str), header)))
            };
            div()
                .role(Role::Table)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .overflow(Overflow::Hidden)
                .child(line(head, true).background(move || c.get().fill))
                .children(rows.iter().map(|r| line(r, false)))
        }
    }
}

/// The sources, numbered; a jumped-to one keeps a fill for 1.6 s.
fn sources(cx: Cx) -> Div {
    let Cx { c, data, .. } = cx;
    let head = FocusHandle::new();
    takes_focus(cx, format!("section:{SOURCES}"), head);
    gui::on_cleanup(move || {
        if cx.tops.is_alive() {
            cx.tops.update(|t| t.retain(|(x, _)| x != SOURCES));
        }
    });
    div()
        .named("research-report-sources")
        .role(Role::Region)
        .aria_label(Some("Sources".to_owned()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .margin_top(48.0)
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let y = gui::untrack(|| cx.in_content(b.y));
            let known = cx
                .tops
                .with_untracked(|t| t.iter().any(|(x, top)| x == SOURCES && (top - y).abs() < 0.5));
            if !known {
                cx.tops.update(|t| {
                    t.retain(|(x, _)| x != SOURCES);
                    t.push((SOURCES.to_owned(), y));
                });
            }
        })
        .child(
            text("Sources")
                .named("research-report-heading")
                .role(Role::Heading)
                .track_focus(head)
                .tab_stop(|| false)
                .text_size(20.0)
                .line_height(LineHeight::Px(28.0))
                .font_weight(600),
        )
        .child(
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(each(
                    move || data.with(|p| p.sources.iter().cloned().enumerate().collect::<Vec<_>>()),
                    |(i, s): &(usize, ReportSource)| (*i, s.url.clone()),
                    move |row| {
                        let n = row.key().0.saturating_add(1);
                        let focus = FocusHandle::new();
                        takes_focus(cx, format!("source:{n}"), focus);
                        let i = Interaction::new();
                        let lit = move || cx.lit.get() == Some(n);
                        let url = move || row.with_item(|(_, s)| s.url.clone());
                        div().named("research-report-source").role(Role::ListItem).child(
                            div()
                                .role(Role::Link)
                                .aria_label(move || row.with_item(|(_, s)| Some(format!("{n}. {}", s.title))))
                                .focusable()
                                .track_focus(focus)
                                .interaction(i)
                                .cursor(Cursor::Pointer)
                                .display(Display::Flex)
                                .gap(10.0)
                                .padding_x(8.0)
                                .padding_y(6.0)
                                .radius(move || c.get().radius.md)
                                .background(move || {
                                    if lit() {
                                        Some(c.get().fill_active)
                                    } else if i.hovered() {
                                        Some(c.get().fill_hover)
                                    } else {
                                        None
                                    }
                                })
                                .transition(Properties::COLORS)
                                .duration_ms(300.0)
                                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .text_size(13.0)
                                .on_click(move |_| cx.open(gui::untrack(url)))
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) {
                                        cx.open(gui::untrack(url));
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(
                                    text(format!("{n}."))
                                        .aria_hidden(true)
                                        .width(20.0)
                                        .flex_shrink(0.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    div()
                                        .aria_hidden(true)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .min_width(0.0)
                                        .child(
                                            text_bound(move || row.with_item(|(_, s)| s.title.clone()))
                                                .text_color(move || c.get().fg),
                                        )
                                        .child(
                                            text_bound(move || row.with_item(|(_, s)| domain_of(&s.url)))
                                                .text_size(12.0)
                                                .text_color(move || c.get().fg_subtle),
                                        ),
                                ),
                        )
                    },
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_text_reads_citations_links_and_marks() {
        let parsed = inline("Speed **rose** [3, 4]. See [WCAG](https://w3.org) and `ch` *now*.");
        assert!(parsed.contains(&Inline::Cite(vec![3, 4])));
        assert!(parsed.contains(&Inline::Link {
            label: "WCAG".to_owned(),
            url: "https://w3.org".to_owned()
        }));
        assert!(parsed.contains(&Inline::Text {
            s: "rose".to_owned(),
            bold: true,
            italic: false,
            code: false
        }));
        assert!(parsed.contains(&Inline::Text {
            s: "Speed ".to_owned(),
            bold: false,
            italic: false,
            code: false
        }));
        assert_eq!(
            inline("a [x] b").len(),
            1,
            "a bracket that is no citation or link stays text"
        );
        assert_eq!(report_slug("How long should a line be?"), "how-long-should-a-line-be");
    }
}
