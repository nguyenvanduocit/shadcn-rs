//! Markdown: an answer's text as blocks: headings, paragraphs, lists with tasks, quotes, code blocks (Mermaid
//! fences drawn as diagrams), display and inline math, tables, rules and images.
//!
//! It is built for a streamed answer. The text is read incrementally (from its last two blocks), each block is a
//! row that keeps one signal for its life, and a token changes the last block's signal alone: earlier blocks are
//! neither read again nor rebuilt. While streaming, the last block heals what is still arriving (an unclosed `**`
//! styles to the end, a half link shows its label), a caret follows the last paragraph, and when the answer ends
//! it is announced once.
//!
//! A link asks before it opens (the full address in a dialog) unless `on_link_check` vouches for it; opening is
//! the caller's (`on_link`): gui does not open addresses.

use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::image::ImageSource;
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Div, Element, Icon, NamedKey, Role, Signal, Span, div, icon, span, text_bound, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::code_block::{CodeBlockProps, code_block, parse_lines};
use crate::content::image::{ImageItem, ImageProps, message_image};
use crate::content::inline_code::inline_code_span;
use crate::content::markdown_parse::{Block, Inline, InlineOptions, Item, Reader, inlines};
use crate::content::math::{MathProps, math, parse_tex, to_text};
use crate::content::mermaid::{MermaidProps, mermaid};
use crate::content::rows::Rows;
use crate::content::streaming_text::{Cadence, announcer, caret, use_cadence, use_waiting};
use crate::content::table::{CellRenderer, TableData, TableProps, table};
use crate::primitives::dialog::{DialogSize, dialog};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Text size and line height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Density {
    /// 15 on 24: a chat column.
    #[default]
    Compact,
    /// 16 on 26: a reading pane.
    Comfortable,
}

impl Density {
    fn metrics(self) -> (f32, f32) {
        match self {
            Self::Compact => (15.0, 24.0),
            Self::Comfortable => (16.0, 26.0),
        }
    }
}

/// Decides whether an address opens without asking: `true` vouches for it.
pub type LinkCheck = Rc<dyn Fn(&str) -> bool>;

/// Turns an image's address into a picture (the app loads it); without one an image shows its alt text.
pub type ImageResolver = Rc<dyn Fn(&str) -> Option<ImageSource>>;

/// What a Markdown block shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct MarkdownProps {
    /// The text so far.
    pub text: Value<String>,
    /// More may arrive.
    pub streaming: Value<bool>,
    /// Reveal a bursty stream at a steady pace; off by default.
    pub cadence: Value<Option<Cadence>>,
    /// A caret after the last paragraph while streaming; on by default.
    pub caret: Value<bool>,
    /// One polite announcement when the answer ends; on by default.
    pub announce: Value<bool>,
    /// A link asks before it opens; on by default.
    pub link_safety: Value<bool>,
    /// `$…$` is inline math as well as `\(…\)`; off by default (prices).
    pub single_dollar: Value<bool>,
    /// Line numbers in every code block.
    pub line_numbers: Value<bool>,
    /// Text size and line height.
    pub density: Value<Density>,
    /// Opens an address (after the check or the dialog).
    pub on_link: Option<Callback<String>>,
    /// Vouches for an address so it opens without asking.
    pub on_link_check: Option<LinkCheck>,
    /// Loads an image's address.
    pub image: Option<ImageResolver>,
}

impl Default for MarkdownProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            streaming: Value::Fixed(false),
            cadence: Value::Fixed(None),
            caret: Value::Fixed(true),
            announce: Value::Fixed(true),
            link_safety: Value::Fixed(true),
            single_dollar: Value::Fixed(false),
            line_numbers: Value::Fixed(false),
            density: Value::Fixed(Density::Compact),
            on_link: None,
            on_link_check: None,
            image: None,
        }
    }
}

impl MarkdownProps {
    setters!(
        on_link: Option<Callback<String>>,
        on_link_check: Option<LinkCheck>,
        image: Option<ImageResolver>
    );
    value_setters!(
        /// Set [`text`](Self::text): a value or a closure.
        text: String,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`cadence`](Self::cadence): a value or a closure.
        cadence: Option<Cadence>,
        /// Set [`caret`](Self::caret): a value or a closure.
        caret: bool,
        /// Set [`announce`](Self::announce): a value or a closure.
        announce: bool,
        /// Set [`link_safety`](Self::link_safety): a value or a closure.
        link_safety: bool,
        /// Set [`single_dollar`](Self::single_dollar): a value or a closure.
        single_dollar: bool,
        /// Set [`line_numbers`](Self::line_numbers): a value or a closure.
        line_numbers: bool,
        /// Set [`density`](Self::density): a value or a closure.
        density: Density,
    );
}

/// What a block row is, which picks its view; its content is read from the row's signal.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Heading(u8),
    Paragraph,
    List(bool),
    Quote,
    Code,
    Mermaid,
    Math,
    Table(usize),
    Rule,
    Image,
}

fn kind(b: &Block) -> Kind {
    match b {
        Block::Heading { level, .. } => Kind::Heading(*level),
        Block::Paragraph(_) => Kind::Paragraph,
        Block::List { start, .. } => Kind::List(start.is_some()),
        Block::Quote(_) => Kind::Quote,
        Block::Code { lang, .. } if lang == "mermaid" => Kind::Mermaid,
        Block::Code { .. } => Kind::Code,
        Block::Math { .. } => Kind::Math,
        Block::Table { headers, .. } => Kind::Table(headers.len()),
        Block::Rule => Kind::Rule,
        Block::Image { .. } => Kind::Image,
    }
}

/// What every block reads: the theme, the stream's state, the link handler, the options.
#[derive(Clone)]
struct Env {
    c: ChatcnHandle,
    streaming: gui::Computed<bool>,
    caret_on: gui::Computed<bool>,
    waiting: Signal<bool>,
    count: Rows<Block>,
    single_dollar: gui::Computed<bool>,
    line_numbers: gui::Computed<bool>,
    open: Rc<dyn Fn(String)>,
    image: Option<ImageResolver>,
}

impl Env {
    fn last(&self, i: usize) -> bool {
        i.saturating_add(1) == self.count.len()
    }

    fn options(&self, i: usize) -> InlineOptions {
        InlineOptions {
            single_dollar: self.single_dollar.get(),
            heal: self.streaming.get() && self.last(i),
        }
    }
}

/// A Markdown block.
#[must_use]
pub fn markdown(props: MarkdownProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let MarkdownProps {
            text,
            streaming,
            cadence,
            caret: caret_prop,
            announce,
            link_safety,
            single_dollar,
            line_numbers,
            density,
            on_link,
            on_link_check,
            image,
        } = props;
        let streaming = gui::Computed::new(move || crate::read(&streaming));
        let shown = use_cadence(
            {
                let text = text.clone();
                move || crate::read(&text)
            },
            move || streaming.get(),
            move || crate::read(&cadence),
        );
        let reader: Signal<Reader> = Signal::new(Reader::default());
        let blocks = Rows::new(move || {
            shown.with(|t| reader.update(|r| r.feed(t)));
            reader.with_untracked(Reader::blocks)
        });
        let waiting = use_waiting(move || shown.with(String::len));
        let caret_on = gui::Computed::new(move || streaming.get() && crate::read(&caret_prop));
        let pending: Signal<String> = Signal::new(String::new());
        let asking = Signal::new(false);
        let on_link_open = on_link.clone();
        let open: Rc<dyn Fn(String)> = Rc::new(move |url: String| {
            let vouched = on_link_check.as_ref().is_some_and(|check| check(&url));
            if vouched || !gui::untrack(|| crate::read(&link_safety)) {
                if let Some(f) = &on_link_open {
                    f.call(url);
                }
            } else {
                pending.set(url);
                asking.set(true);
            }
        });
        let env = Env {
            c,
            streaming,
            caret_on,
            waiting,
            count: blocks,
            single_dollar: gui::Computed::new(move || crate::read(&single_dollar)),
            line_numbers: gui::Computed::new(move || crate::read(&line_numbers)),
            open,
            image,
        };
        let metrics = gui::Computed::new(move || crate::read(&density).metrics());
        let finished = move || (!streaming.get() && crate::read(&announce)).then(|| crate::read(&text));
        let confirm = dialog(DialogSize::Sm, "Open this link?", move |p| {
            let on_link = on_link.clone();
            p.named("markdown-link-dialog")
                .child(
                    text_bound(move || pending.get())
                        .named("markdown-link-address")
                        .font_family(move || c.mono())
                        .text_size(13.0)
                        .text_color(move || c.get().fg),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::End)
                        .gap(8.0)
                        .margin_top(16.0)
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("markdown-link-cancel")
                                .child("Cancel")
                                .into_div()
                                .on_click(move |_| asking.set(false)),
                        )
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("markdown-link-open")
                                .child("Open link")
                                .into_div()
                                .on_click(move |_| {
                                    asking.set(false);
                                    if let Some(f) = &on_link {
                                        f.call(pending.get_untracked());
                                    }
                                }),
                        ),
                )
        })
        .open(asking);
        div()
            .named("markdown")
            // Still arriving while it streams (`aria-busy`); the finished text is announced once.
            .aria_busy(move || streaming.get())
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .min_width(0.0)
            .text_size(move || metrics.get().0)
            .line_height(move || LineHeight::Px(metrics.get().1))
            .text_color(move || c.get().fg)
            .child(blocks.view(move |i, block| block_view(env.clone(), i, block)))
            .child(announcer("markdown-announce", finished))
            .child(confirm)
    })
    .into_element()
}

fn block_view(env: Env, i: usize, block: Signal<Block>) -> Element {
    dynamic_view(
        move || block.with(kind),
        move |k: &Kind| match k {
            Kind::Heading(level) => heading(env.clone(), i, block, *level).into_element(),
            Kind::Paragraph => paragraph(env.clone(), i, block).into_element(),
            Kind::List(ordered) => list(env.clone(), i, block, *ordered).into_element(),
            Kind::Quote => quote(env.clone(), i, block).into_element(),
            Kind::Code => code(env.clone(), i, block),
            Kind::Mermaid => diagram(env.clone(), i, block),
            Kind::Math => display_math(env.clone(), i, block),
            Kind::Table(_) => grid(env.clone(), block),
            Kind::Rule => div()
                .named("markdown-rule")
                .height(1.0)
                .margin_y(8.0)
                .background(move || env.c.get().border)
                .into_element(),
            Kind::Image => picture(env.clone(), block),
        },
    )
    .into_element()
}

/// Which link is which while spans are made: the next link's number, and the one the keyboard is on (ringed).
struct LinkMarks {
    next: usize,
    ring: Option<usize>,
}

/// The runs of `text` as spans.
fn spans(env: &Env, runs: &[Inline], out: &mut Vec<Span>, style: Style, marks: &mut LinkMarks) {
    let t = env.c.get();
    for r in runs {
        match r {
            Inline::Text(s) => out.push(style.apply(span(s.clone()))),
            Inline::Break => out.push(span("\n")),
            Inline::Strong(inner) => spans(env, inner, out, Style { strong: true, ..style }, marks),
            Inline::Emphasis(inner) => spans(env, inner, out, Style { em: true, ..style }, marks),
            Inline::Strike(inner) => spans(env, inner, out, Style { strike: true, ..style }, marks),
            Inline::Code(code) => out.push(inline_code_span(env.c, code.clone())),
            Inline::Math(tex) => {
                let shown = parse_tex(tex).map_or_else(|_| tex.clone(), |n| to_text(&n));
                out.push(style.apply(span(shown)).italic(true));
            }
            Inline::Link { label, url } => {
                let ringed = marks.ring == Some(marks.next);
                marks.next = marks.next.saturating_add(1);
                let mut inner = Vec::new();
                spans(env, label, &mut inner, style, marks);
                for s in inner {
                    let (open, url) = (env.open.clone(), url.clone());
                    let s = s
                        .text_color(t.primary)
                        .underline(true)
                        .cursor(Cursor::Pointer)
                        .on_click(move |_| open(url.clone()));
                    // The keyboard's link wears the focus ring's tint (a span has no outline of its own).
                    out.push(if ringed {
                        s.background(t.primary.opacity(0.16)).radius(t.radius.xs)
                    } else {
                        s
                    });
                }
            }
        }
    }
}

/// The addresses of the links in `runs`, in reading order.
fn link_urls(runs: &[Inline], out: &mut Vec<String>) {
    for r in runs {
        match r {
            Inline::Link { url, .. } => out.push(url.clone()),
            Inline::Strong(inner) | Inline::Emphasis(inner) | Inline::Strike(inner) => link_urls(inner, out),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Style {
    strong: bool,
    em: bool,
    strike: bool,
}

impl Style {
    fn apply(self, s: Span) -> Span {
        let s = if self.strong { s.font_weight(600) } else { s };
        let s = if self.em { s.italic(true) } else { s };
        if self.strike { s.line_through(true) } else { s }
    }
}

fn runs_of(env: &Env, i: usize, text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut marks = LinkMarks { next: 0, ring: None };
    spans(
        env,
        &inlines(text, env.options(i)),
        &mut out,
        Style::default(),
        &mut marks,
    );
    out
}

/// Spans and, on the last block while streaming, the caret after them.
///
/// A block with links is one Tab stop (spans cannot take focus): Tab and Shift+Tab, or the arrows, move between
/// its links and leave it past the last (or first); Enter opens the ringed link. One stop per block keeps Tab
/// order in reading order at any number of links, and no node is added per link.
fn flowing(env: Env, i: usize, text: impl Fn() -> String + 'static) -> Div {
    let at_end = env.clone();
    let caret_env = env.clone();
    let runs = {
        let env = env.clone();
        gui::Computed::new(move || inlines(&text(), env.options(i)))
    };
    let links = gui::Computed::new(move || {
        runs.with(|r| {
            let mut out = Vec::new();
            link_urls(r, &mut out);
            out
        })
    });
    let current = Signal::new(0_usize);
    let interaction = gui::Interaction::new();
    // Leaving the block starts the next visit at its first link.
    let _reset = gui::watch(
        move || interaction.focused(),
        move |focused, _| {
            if !*focused {
                current.set(0);
            }
        },
    );
    let open = env.open.clone();
    let on_key = move |ev: &gui::KeyEvent| -> bool {
        let n = links.with_untracked(Vec::len);
        if n == 0 {
            return false;
        }
        let at = current.get_untracked().min(n.saturating_sub(1));
        let back = (ev.is(NamedKey::Tab) && ev.modifiers.shift) || ev.is(NamedKey::ArrowLeft);
        let forth = (ev.is(NamedKey::Tab) && !ev.modifiers.shift) || ev.is(NamedKey::ArrowRight);
        if ev.is(NamedKey::Enter) {
            if let Some(url) = links.with_untracked(|l| l.get(at).cloned()) {
                open(url);
            }
            true
        } else if forth && at.saturating_add(1) < n {
            current.set(at.saturating_add(1));
            true
        } else if back && at > 0 {
            current.set(at.saturating_sub(1));
            true
        } else {
            false
        }
    };
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::End)
        .min_width(0.0)
        .interaction(interaction)
        .focusable()
        .tab_stop(move || links.with(|l| !l.is_empty()))
        .on_key_down(on_key)
        .child(
            text_spans(move || {
                let ring = interaction.focus_visible().then(|| current.get());
                let mut out = Vec::new();
                let mut marks = LinkMarks { next: 0, ring };
                runs.with(|r| spans(&env, r, &mut out, Style::default(), &mut marks));
                out
            })
            .min_width(0.0)
            .flex_shrink(1.0),
        )
        .child(show(
            move || at_end.caret_on.get() && at_end.last(i),
            move || caret(caret_env.c, caret_env.waiting),
        ))
}

fn heading(env: Env, i: usize, block: Signal<Block>, level: u8) -> Div {
    let (size, weight) = match level {
        1 => (22.0, 600),
        2 => (19.0, 600),
        3 => (17.0, 600),
        _ => (15.0, 600),
    };
    flowing(env, i, move || {
        block.with(|b| match b {
            Block::Heading { text, .. } => text.clone(),
            _ => String::new(),
        })
    })
    .named("markdown-heading")
    .role(Role::Heading)
    .aria_level(usize::from(level))
    .text_size(size)
    .font_weight(weight)
    .margin_top(if level <= 2 { 8.0 } else { 4.0 })
}

fn paragraph(env: Env, i: usize, block: Signal<Block>) -> Div {
    flowing(env, i, move || {
        block.with(|b| match b {
            Block::Paragraph(t) => t.clone(),
            _ => String::new(),
        })
    })
    .named("markdown-paragraph")
}

fn quote(env: Env, i: usize, block: Signal<Block>) -> Div {
    let c = env.c;
    flowing(env, i, move || {
        block.with(|b| match b {
            Block::Quote(t) => t.clone(),
            _ => String::new(),
        })
    })
    .named("markdown-quote")
    .border_left(2.0)
    .border_color(move || c.get().border_hover)
    .padding_left(12.0)
    .text_color(move || c.get().fg_muted)
}

fn items_of(block: Signal<Block>) -> impl Fn() -> Vec<Item> + Copy {
    move || {
        block.with(|b| match b {
            Block::List { items, .. } => items.clone(),
            _ => Vec::new(),
        })
    }
}

fn list(env: Env, i: usize, block: Signal<Block>, ordered: bool) -> Div {
    let items = items_of(block);
    let start = move || {
        block.with(|b| match b {
            Block::List { start, .. } => start.unwrap_or(1),
            _ => 1,
        })
    };
    let item_env = env;
    div()
        .named("markdown-list")
        .role(Role::List)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(each(
            move || (0..items().len()).collect::<Vec<_>>(),
            |k: &usize| *k,
            move |row| {
                let k = row.key();
                let item = gui::Computed::new(move || items().get(k).cloned().unwrap_or_default());
                let marker = move || {
                    if ordered {
                        format!("{}.", start().saturating_add(u64::try_from(k).unwrap_or(0)))
                    } else {
                        "•".to_owned()
                    }
                };
                item_view(item_env.clone(), i, item, Rc::new(marker), 0)
            },
        ))
}

fn item_view(env: Env, i: usize, item: gui::Computed<Item>, marker: Rc<dyn Fn() -> String>, depth: u8) -> Div {
    let c = env.c;
    let children_env = env.clone();
    let task = move || item.with(|it| it.task);
    div()
        .named("markdown-item")
        .role(Role::ListItem)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .child(dynamic_view(task, move |t: &Option<bool>| match t {
                    Some(done) => {
                        let done = *done;
                        div()
                            .named("markdown-task")
                            .role(Role::CheckBox)
                            .aria_checked(Some(done))
                            .size(16.0)
                            .margin_top(4.0)
                            .flex_shrink(0.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .border(1.0)
                            .radius(move || c.get().radius.xs)
                            .border_color(move || if done { c.get().primary } else { c.get().border_hover })
                            .background(move || done.then(|| c.get().primary))
                            .text_color(move || c.get().bg)
                            .child(show(move || done, || icon(Icon::Check).size(12.0)))
                            .into_element()
                    }
                    None => text_bound({
                        let marker = marker.clone();
                        move || marker()
                    })
                    .named("markdown-marker")
                    .aria_hidden(true)
                    .min_width(16.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle)
                    .into_element(),
                }))
                .child(flowing(env, i, move || item.with(|it| it.text.clone())).flex_grow(1.0)),
        )
        .child(show(
            move || depth == 0 && item.with(|it| !it.children.is_empty()),
            move || {
                let env = children_env.clone();
                div()
                    .role(Role::List)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .padding_left(24.0)
                    .child(each(
                        move || (0..item.with(|it| it.children.len())).collect::<Vec<_>>(),
                        |k: &usize| *k,
                        move |row| {
                            let k = row.key();
                            let child = gui::Computed::new(move || {
                                item.with(|it| it.children.get(k).cloned().unwrap_or_default())
                            });
                            item_view(env.clone(), i, child, Rc::new(|| "◦".to_owned()), 1)
                        },
                    ))
            },
        ))
}

fn code_parts(block: Signal<Block>) -> impl Fn() -> (String, String, String, bool) + Copy {
    move || {
        block.with(|b| match b {
            Block::Code {
                lang,
                meta,
                code,
                closed,
            } => (lang.clone(), meta.clone(), code.clone(), *closed),
            _ => Default::default(),
        })
    }
}

/// `title="retry.ts"` in a fence's meta.
fn meta_title(meta: &str) -> Option<String> {
    let rest = meta.split_once("title=")?.1;
    let rest = rest.strip_prefix('"')?;
    Some(rest.split_once('"')?.0.to_owned())
}

/// `{3-5,9}` in a fence's meta.
fn meta_lines(meta: &str) -> Vec<usize> {
    meta.split_once('{')
        .and_then(|(_, r)| r.split_once('}'))
        .map(|(spec, _)| parse_lines(spec))
        .unwrap_or_default()
}

fn code(env: Env, i: usize, block: Signal<Block>) -> Element {
    let parts = code_parts(block);
    let streaming = env.streaming;
    let line_numbers = env.line_numbers;
    let count = env.count;
    code_block(
        CodeBlockProps::default()
            .code(move || parts().2)
            .language(move || parts().0)
            .filename(move || meta_title(&parts().1))
            .highlight_lines(move || meta_lines(&parts().1))
            .show_line_numbers(move || line_numbers.get() || parts().1.contains("showLineNumbers"))
            .streaming(move || !parts().3 && streaming.get() && i.saturating_add(1) == count.len()),
    )
    .into_element()
}

fn diagram(env: Env, i: usize, block: Signal<Block>) -> Element {
    let parts = code_parts(block);
    let streaming = env.streaming;
    let count = env.count;
    mermaid(
        MermaidProps::default()
            .chart(move || parts().2)
            .title(move || meta_title(&parts().1))
            .streaming(move || !parts().3 && streaming.get() && i.saturating_add(1) == count.len()),
    )
}

fn display_math(env: Env, i: usize, block: Signal<Block>) -> Element {
    let streaming = env.streaming;
    let count = env.count;
    let tex = move || {
        block.with(|b| match b {
            Block::Math { tex, closed } => (tex.clone(), *closed),
            _ => Default::default(),
        })
    };
    math(
        MathProps::default()
            .tex(move || tex().0)
            .display(true)
            .streaming(move || !tex().1 && streaming.get() && i.saturating_add(1) == count.len()),
    )
}

fn grid(env: Env, block: Signal<Block>) -> Element {
    let cell_env = env;
    let cell: CellRenderer = Rc::new(move |_c, s: &str| runs_of(&cell_env, usize::MAX, s));
    table(
        TableProps::default()
            .data(move || {
                block.with(|b| match b {
                    // The table right-aligns the columns that read as numbers itself.
                    Block::Table { headers, rows, .. } => TableData::new(headers.clone(), rows.clone()),
                    _ => TableData::default(),
                })
            })
            .cell(move |c, s: &str| cell(c, s)),
    )
}

fn picture(env: Env, block: Signal<Block>) -> Element {
    dynamic_view(
        move || {
            block.with(|b| match b {
                Block::Image { alt, src } => (alt.clone(), src.clone()),
                _ => Default::default(),
            })
        },
        move |(alt, src): &(String, String)| picture_of(env.clone(), alt.clone(), src.clone()),
    )
    .into_element()
}

fn picture_of(env: Env, alt: String, src: String) -> Element {
    let c = env.c;
    match env.image.as_ref().and_then(|load| load(&src)) {
        Some(source) => message_image(ImageProps::default().item(ImageItem::new(alt).source(Some(source)))),
        None => {
            let open = env.open.clone();
            text_spans(move || {
                let open = open.clone();
                let src = src.clone();
                vec![
                    span(if alt.is_empty() { src.clone() } else { alt.clone() })
                        .text_color(c.get().primary)
                        .underline(true)
                        .cursor(Cursor::Pointer)
                        .on_click(move |_| open(src.clone())),
                ]
            })
            .named("markdown-image-link")
            .into_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fence_meta_names_its_title_and_marked_lines() {
        assert_eq!(meta_title("title=\"retry.ts\" {2-3}"), Some("retry.ts".to_owned()));
        assert_eq!(meta_lines("title=\"retry.ts\" {2-3}"), vec![2, 3]);
        assert_eq!(meta_title("showLineNumbers"), None);
    }
}
