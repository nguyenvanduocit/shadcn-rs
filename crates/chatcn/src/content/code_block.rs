//! Code block: shadcn's code block (one paragraph per line, highlighted line by line and only where a line
//! changed, so a streaming block re-tokenizes the line being written alone) in chatcn's surface, with the file
//! name or language over it, wrap and copy, line numbers, marked lines, a long block collapsed behind "Show N more
//! lines", and several files under tabs ([`code_block_tabs`]).
//!
//! The code is a labelled, focusable region ("TypeScript code") that reads left to right. Wrap is a toggle with
//! its pressed state; Copy is heard as Copied. A block that streamed in never collapses, so a reader keeps their
//! place.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Div, Element, Icon, Model, Role, Signal, div, icon, text_bound};
use shadcn::{
    ButtonSize, ButtonVariant, CodeBlockContentProps, CodeBlockLineVariant, button, code_block as shadcn_code_block,
};

use crate::content::streaming_text::{caret, use_waiting};
use crate::hooks::copy::{Copier, use_copy};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a code block shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct CodeBlockProps {
    /// The source.
    pub code: Value<String>,
    /// Its language (`ts`, `sh`, `py` and other aliases resolve); plain text when unknown.
    pub language: Value<String>,
    /// Shown over the code instead of the language.
    pub filename: Value<Option<String>>,
    /// More may arrive: the caret shows and the block never collapses.
    pub streaming: Value<bool>,
    /// A gutter of line numbers.
    pub show_line_numbers: Value<bool>,
    /// The first line's number.
    pub start_line: Value<usize>,
    /// The marked lines, by number ([`parse_lines`] reads `"3-5,9"`).
    pub highlight_lines: Value<Vec<usize>>,
    /// Lines shown before "Show N more lines"; never collapsed when `None`. 24 by default.
    pub collapse_after: Value<Option<usize>>,
    /// The code alone, without the header.
    pub hide_header: Value<bool>,
    /// Extra header actions, before Copy.
    pub actions: Option<Rc<dyn Fn() -> Element>>,
}

impl Default for CodeBlockProps {
    fn default() -> Self {
        Self {
            code: Value::Fixed(String::new()),
            language: Value::Fixed(String::new()),
            filename: Value::Fixed(None),
            streaming: Value::Fixed(false),
            show_line_numbers: Value::Fixed(false),
            start_line: Value::Fixed(1),
            highlight_lines: Value::Fixed(Vec::new()),
            collapse_after: Value::Fixed(Some(24)),
            hide_header: Value::Fixed(false),
            actions: None,
        }
    }
}

impl CodeBlockProps {
    value_setters!(
        /// Set [`code`](Self::code): a value or a closure.
        code: String,
        /// Set [`language`](Self::language): a value or a closure.
        language: String,
        /// Set [`filename`](Self::filename): a value or a closure.
        filename: Option<String>,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`show_line_numbers`](Self::show_line_numbers): a value or a closure.
        show_line_numbers: bool,
        /// Set [`start_line`](Self::start_line): a value or a closure.
        start_line: usize,
        /// Set [`highlight_lines`](Self::highlight_lines): a value or a closure.
        highlight_lines: Vec<usize>,
        /// Set [`collapse_after`](Self::collapse_after): a value or a closure.
        collapse_after: Option<usize>,
        /// Set [`hide_header`](Self::hide_header): a value or a closure.
        hide_header: bool,
    );

    /// Set [`actions`](Self::actions): built each time the header is.
    #[must_use]
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// `"3-5,9"` as the lines it names: `[3, 4, 5, 9]`. Parts that are not numbers or ranges are skipped.
#[must_use]
pub fn parse_lines(spec: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                    lines.extend(a.min(b)..=a.max(b).min(a.min(b).saturating_add(10_000)));
                }
            }
            None => lines.extend(part.parse::<usize>().ok()),
        }
    }
    lines
}

/// A language's name as a reader says it: `ts` is "TypeScript".
#[must_use]
pub fn language_name(language: &str) -> String {
    let name = match language.to_lowercase().as_str() {
        "ts" | "typescript" | "mts" | "cts" => "TypeScript",
        "tsx" => "TSX",
        "js" | "javascript" | "mjs" | "cjs" => "JavaScript",
        "jsx" => "JSX",
        "py" | "python" => "Python",
        "rs" | "rust" => "Rust",
        "sh" | "bash" | "shell" | "shellscript" | "zsh" => "Bash",
        "sql" => "SQL",
        "diff" | "patch" => "Diff",
        "json" => "JSON",
        "css" => "CSS",
        "html" => "HTML",
        "yaml" | "yml" => "YAML",
        "md" | "markdown" => "Markdown",
        "go" => "Go",
        "" | "text" | "txt" | "plain" => "Text",
        other => return other.to_owned(),
    };
    name.to_owned()
}

/// The language a file name's extension suggests (`lib/retry.ts` is `ts`).
#[must_use]
pub fn language_of(filename: &str) -> String {
    filename
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// One line of code in pixels at the block's 13 px mono.
const LINE: f32 = 13.0 * 1.625;
/// The code's inset above its first line.
const TOP: f32 = 12.0;

/// A code block being built: whether it wraps is the caller's (`wrap`), or its own (`default_wrap`).
#[must_use]
pub struct CodeBlock {
    props: CodeBlockProps,
    wrap: Bind<bool>,
}

/// A code block showing `props`.
pub fn code_block(props: CodeBlockProps) -> CodeBlock {
    CodeBlock {
        props,
        wrap: Bind::default_value(false),
    }
}

impl CodeBlock {
    /// Whether long lines wrap is the caller's, both ways.
    pub fn wrap(mut self, wrap: impl Into<Model<bool>>) -> Self {
        self.wrap = self.wrap.with_model(wrap);
        self
    }

    /// Long lines start wrapped (or not), kept by the block.
    pub fn default_wrap(mut self, wrap: bool) -> Self {
        self.wrap = self.wrap.with_default(wrap);
        self
    }

    /// Hears every change of wrap.
    pub fn on_wrap_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.wrap = self.wrap.on_change(f);
        self
    }
}

/// What the shadcn block is built from: a change of any of these builds it again; the code is not among them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shape {
    language: String,
    title: String,
    numbers: bool,
    start: usize,
    wrap: bool,
    header: bool,
    collapsible: Option<usize>,
}

impl IntoElement for CodeBlock {
    fn into_element(self) -> Element {
        let Self { props, wrap } = self;
        once::component(move || {
            let c = use_chatcn();
            let wrap = once::use_model(wrap);
            let streaming = props.streaming.clone();
            let is_streaming = move || crate::read(&streaming);
            // A block that ever streamed never collapses.
            let streamed = Signal::new(gui::untrack(&is_streaming));
            let _streamed = gui::watch(is_streaming.clone(), move |s, _| {
                if *s {
                    streamed.set(true);
                }
            });
            let expanded = Signal::new(false);
            let copier = use_copy();
            let code = props.code.clone();
            let waiting = use_waiting(move || crate::read(&code).len());
            let shape = {
                let p = props.clone();
                move || {
                    let language = crate::read(&p.language);
                    let title = crate::read(&p.filename).unwrap_or_else(|| language_name(&language));
                    let collapsible = if streamed.get() {
                        None
                    } else {
                        crate::read(&p.collapse_after).filter(|n| p.code_lines() > *n)
                    };
                    Shape {
                        language,
                        title,
                        numbers: crate::read(&p.show_line_numbers),
                        start: crate::read(&p.start_line),
                        wrap: wrap.get().unwrap_or(false),
                        header: !crate::read(&p.hide_header),
                        collapsible,
                    }
                }
            };
            let view_props = props;
            let busy = is_streaming.clone();
            div()
                .named("chatcn-code-block")
                .aria_busy(busy)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .child(dynamic_view(shape, move |shape| {
                    block(
                        c,
                        &view_props,
                        shape,
                        wrap,
                        copier,
                        expanded,
                        waiting,
                        is_streaming.clone(),
                    )
                }))
        })
        .into_element()
    }
}

impl CodeBlockProps {
    /// How many lines the code has now (tracked).
    fn code_lines(&self) -> usize {
        let code = crate::read(&self.code);
        code.strip_suffix('\n').unwrap_or(&code).split('\n').count()
    }
}

#[expect(clippy::too_many_arguments, reason = "the block's parts, each owned by the instance")]
fn block(
    c: ChatcnHandle,
    p: &CodeBlockProps,
    shape: &Shape,
    wrap: once::UseModel<bool>,
    copier: Copier,
    expanded: Signal<bool>,
    waiting: Signal<bool>,
    streaming: impl Fn() -> bool + Clone + 'static,
) -> Div {
    let content = CodeBlockContentProps::default()
        .wrap(shape.wrap)
        .line_numbers(shape.numbers)
        .start_line(shape.start);
    let code = p.code.clone();
    let marked = p.highlight_lines.clone();
    let start = shape.start;
    let mut b = shadcn_code_block(shadcn::CodeBlockProps::default(), content, move || crate::read(&code))
        .language(shape.language.clone())
        .mark(move |i, _| {
            if crate::read(&marked).contains(&start.saturating_add(i)) {
                CodeBlockLineVariant::Highlighted
            } else {
                CodeBlockLineVariant::Default
            }
        });
    if shape.header {
        let mut actions: Vec<Element> = Vec::new();
        if let Some(f) = &p.actions {
            actions.push(f());
        }
        actions.push(wrap_button(c, wrap).into_element());
        let copy_code = p.code.clone();
        actions.push(copy_button(c, copier, move || crate::read(&copy_code)).into_element());
        b = b.header(None, shape.title.clone(), actions);
    }
    let label = format!("{} code", language_name(&shape.language));
    let collapse = shape.collapsible;
    let caret_on = streaming;
    b = b.content_style(move |d| {
        d.aria_label(label)
            .role(Role::ScrollView)
            .position(Position::Relative)
            .max_height(move || match collapse {
                Some(n) if !expanded.get() => Length::Px(TOP + LINE * f32::from(u16::try_from(n).unwrap_or(u16::MAX))),
                _ => Length::Auto,
            })
            .child(show(caret_on, move || {
                div()
                    .position(Position::Absolute)
                    .bottom(2.0)
                    .left(12.0)
                    .child(caret(c, waiting))
            }))
    });
    if let Some(n) = collapse {
        let code = p.code.clone();
        b = b.footer(move |f| {
            f.child(show(
                move || !expanded.get(),
                move || {
                    let code = code.clone();
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("code-block-more")
                        .child(text_bound(move || {
                            let total = {
                                let code = crate::read(&code);
                                code.strip_suffix('\n').unwrap_or(&code).split('\n').count()
                            };
                            let more = total.saturating_sub(n);
                            format!("Show {more} more {}", if more == 1 { "line" } else { "lines" })
                        }))
                        .on_click(move |_| expanded.set(true))
                },
            ))
        });
    }
    b.border_color(move || c.get().border)
        .background(move || c.get().card)
        .radius(move || c.get().radius.lg)
        .text_size(13.0)
        .build()
}

/// The wrap toggle: pressed while lines wrap.
fn wrap_button(c: ChatcnHandle, wrap: once::UseModel<bool>) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named("code-block-wrap")
        .into_div()
        .aria_label("Wrap lines".to_owned())
        .aria_pressed(move || Some(wrap.get().unwrap_or(false)))
        .text_color(move || {
            if wrap.get().unwrap_or(false) {
                c.get().fg
            } else {
                c.get().fg_subtle
            }
        })
        .child(icon(Icon::WrapText).size(14.0))
        .on_click(move |_| wrap.set(!wrap.get_untracked().unwrap_or(false)))
}

/// A copy button heard as Copy, then Copied; its glyph swaps to a check over 150 ms.
pub(crate) fn copy_button(c: ChatcnHandle, copier: Copier, value: impl Fn() -> String + 'static) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named("copy")
        .into_div()
        .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy" }.to_owned()))
        .text_color(move || c.get().fg_subtle)
        .on_click(move |_| copier.copy(value()))
        .child(dynamic_view(
            move || copier.copied(),
            |copied| {
                icon(if *copied { Icon::Check } else { Icon::Copy })
                    .size(14.0)
                    .animation(motion::swap_in(0.9))
            },
        ))
}

/// One file of [`code_block_tabs`].
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CodeFile {
    /// Its name; the tab's label and, by its extension, the language.
    pub name: String,
    /// Its source.
    pub code: String,
    /// Its language, when the extension does not say it.
    pub language: Option<String>,
    /// More may arrive.
    pub streaming: bool,
    /// Its marked lines.
    pub highlight_lines: Vec<usize>,
}

impl CodeFile {
    setters!(
        language: Option<String>,
        streaming: bool,
        highlight_lines: Vec<usize>,
    );

    /// The file `name` holding `code`.
    #[must_use]
    pub fn new(name: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            code: code.into(),
            ..Self::default()
        }
    }
}

/// Several files in one block, under tabs: which one shows is the caller's (`value`) or its own
/// (`default_value`, the first file otherwise).
#[must_use]
pub struct CodeBlockTabs {
    files: Value<Vec<CodeFile>>,
    value: Bind<String>,
}

/// A block of `files` under tabs.
pub fn code_block_tabs<M>(files: impl gui::value::IntoValue<Vec<CodeFile>, M>) -> CodeBlockTabs {
    CodeBlockTabs {
        files: files.into_value(),
        value: Bind::default(),
    }
}

impl CodeBlockTabs {
    /// Which file shows is the caller's, both ways.
    pub fn value(mut self, value: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }

    /// The file named `name` shows first.
    pub fn default_value(mut self, name: impl Into<String>) -> Self {
        self.value = self.value.with_default(name.into());
        self
    }

    /// Hears every change of file.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl IntoElement for CodeBlockTabs {
    fn into_element(self) -> Element {
        let Self { files, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let chosen = once::use_model(value);
            let files_now = files.clone();
            let names = move || crate::read(&files_now).into_iter().map(|f| f.name).collect::<Vec<_>>();
            let first = names.clone();
            let selected = gui::Computed::new(move || {
                chosen
                    .get()
                    .unwrap_or_else(|| first().into_iter().next().unwrap_or_default())
            });
            let file = gui::Computed::new(move || {
                let name = selected.get();
                let all = crate::read(&files);
                all.iter()
                    .find(|f| f.name == name)
                    .or_else(|| all.first())
                    .cloned()
                    .unwrap_or_default()
            });
            let bind = Bind::value(move || selected.get()).on_change(move |v: String| chosen.set(v));
            let list = shadcn::tabs(bind, move |cx| {
                vec![cx.list_each(names.clone(), String::clone, |l, row| {
                    let name = row.key();
                    l.trigger(name.clone(), name)
                })]
            });
            div()
                .named("code-block-tabs")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .child(div().padding_x(8.0).padding_top(8.0).child(list))
                .child(
                    code_block(
                        CodeBlockProps::default()
                            .code(move || file.with(|f| f.code.clone()))
                            .language(move || file.with(|f| f.language.clone().unwrap_or_else(|| language_of(&f.name))))
                            .filename(move || Some(file.with(|f| f.name.clone())))
                            .streaming(move || file.with(|f| f.streaming))
                            .highlight_lines(move || file.with(|f| f.highlight_lines.clone())),
                    )
                    .into_element(),
                )
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_specs_read_ranges_and_single_lines() {
        assert_eq!(parse_lines("3-5,9"), vec![3, 4, 5, 9]);
        assert_eq!(parse_lines(" 2 , x, 7-6"), vec![2, 6, 7]);
        assert_eq!(language_name("ts"), "TypeScript");
        assert_eq!(language_of("lib/retry.ts"), "ts");
    }
}
