//! Code block (`ui/code-block`): monospaced code in a bordered box, with an
//! optional header (title, actions), numbered lines, added, removed and
//! highlighted lines, wrapping, and a copy button.
//!
//! Vue's `group-data-[size|variant]/code-block` and `has-[…]` selectors
//! become [`CodeBlockProps`], which every part takes. Each line is one
//! paragraph of tokens, coloured as Vue's `CodeBlockToken` paints Shiki's
//! (see [`highlighted_lines`]).

mod highlighter;

pub use highlighter::{HighlightedToken, TokenColors, highlight_code, highlighted_lines};

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Icon, Signal, Track, div, icon, span, text};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::design::use_design;
use crate::theme::{ColorRole, Scheme, ThemeHandle, use_theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CodeBlockVariant {
    #[default]
    Default,
    /// Error output: red border and text.
    Destructive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CodeBlockSize {
    #[default]
    Default,
    Sm,
}

/// What a code block's parts read from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CodeBlockProps {
    pub variant: CodeBlockVariant,
    pub size: CodeBlockSize,
}

impl CodeBlockProps {
    fn sm(self) -> bool {
        self.size == CodeBlockSize::Sm
    }

    fn destructive(self) -> bool {
        self.variant == CodeBlockVariant::Destructive
    }

    /// The style's inset of the header, code and footer from the box's edge.
    fn inset(self, design: crate::DesignHandle) -> f32 {
        let parts = design.code_block();
        if self.sm() { parts.inset_small } else { parts.inset }
    }
}

/// A code block has a required body. Its optional header and footer are
/// installed around that body, in reading order.
#[must_use]
pub struct CodeBlock<'a> {
    props: CodeBlockProps,
    root: Div,
    body: Div,
    body_styles: Vec<Box<dyn FnOnce(Div) -> Div + 'a>>,
    header: Option<Div>,
    footer: Option<Div>,
    floating: Option<Div>,
}

pub fn code_block<'a>(
    props: CodeBlockProps,
    content: CodeBlockContentProps,
    lines: impl IntoIterator<Item = CodeBlockLine>,
) -> CodeBlock<'a> {
    CodeBlock {
        props,
        root: block_node(props),
        body: code_block_content(props, content, lines),
        body_styles: Vec::new(),
        header: None,
        footer: None,
        floating: None,
    }
}

impl<'a> CodeBlock<'a> {
    pub fn header(
        mut self,
        glyph: Option<Icon>,
        title: impl Into<String>,
        actions: impl IntoIterator<Item = impl IntoElement>,
    ) -> Self {
        let mut actions = actions.into_iter().peekable();
        let row = actions.peek().is_some().then(|| code_block_actions().children(actions));
        self.header = Some(
            code_block_header(self.props)
                .child(code_block_title(self.props, glyph, title))
                .child(row),
        );
        self
    }

    /// Configure the scrolling area after the header and footer supply their defaults.
    pub fn content_style(mut self, style: impl FnOnce(Div) -> Div + 'a) -> Self {
        self.body_styles.push(Box::new(style));
        self
    }

    pub fn footer(
        mut self,
        fill: impl for<'s> FnOnce(
            crate::base_parts::Parts<'s, crate::base_parts::Content>,
        ) -> crate::base_parts::Parts<'s, crate::base_parts::Content>,
    ) -> Self {
        self.footer = Some(crate::base_parts::build(
            code_block_footer(self.props),
            crate::base_parts::Content,
            fill,
        ));
        self
    }

    /// Give the caller the floating controls with their default fill and focus ring.
    pub fn floating_actions<I>(mut self, buttons: impl FnOnce(FloatingCodeActions) -> I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoElement,
    {
        self.floating = Some(code_block_floating_actions(
            self.props,
            buttons(FloatingCodeActions(())),
        ));
        self
    }

    pub fn build(self) -> Div {
        let body = self
            .body
            .when(self.header.is_some(), |b| {
                b.padding_top(if self.props.sm() { 6.0 } else { 8.0 })
            })
            .when(self.footer.is_some(), |b| b.padding_bottom(8.0));
        self.root
            .child(self.header)
            .child(self.body_styles.into_iter().fold(body, |body, style| style(body)))
            .child(self.footer)
            .child(self.floating)
    }
}

impl IntoElement for CodeBlock<'_> {
    fn into_element(self) -> gui::Element {
        self.build().into_element()
    }
}

impl Fluent for CodeBlock<'_> {}
impl Styled for CodeBlock<'_> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

fn block_node(p: CodeBlockProps) -> Div {
    let t = use_theme();
    let design = use_design();
    let d = div()
        .named("code-block")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .radius(move || t.corner(design.code_block().corner))
        .border(1.0);
    let d = if p.sm() {
        d.text_size(12.0).line_height(16.0)
    } else {
        d.text_size(14.0).line_height(20.0)
    };
    match p.variant {
        CodeBlockVariant::Default => d
            .border_color(move || t.color(ColorRole::Input))
            .text_color(move || t.color(ColorRole::Foreground))
            .background(move || (t.scheme() == Scheme::Dark).then(|| t.color(ColorRole::Input).opacity(0.3))),
        CodeBlockVariant::Destructive => d
            .border_color(move || {
                t.color(ColorRole::Destructive)
                    .opacity(if t.scheme() == Scheme::Dark { 0.4 } else { 0.3 })
            })
            .text_color(move || t.color(ColorRole::Destructive)),
    }
}

/// The row above the code: a [`code_block_title`] and [`code_block_actions`].
#[must_use]
fn code_block_header(p: CodeBlockProps) -> Div {
    let t = use_theme();
    let design = use_design();
    div()
        .named("code-block-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .min_width(0.0)
        .gap(8.0)
        .padding_x(move || p.inset(design))
        .padding_top(move || p.inset(design))
        .text_color(move || {
            t.color(if p.destructive() {
                ColorRole::Destructive
            } else {
                ColorRole::MutedForeground
            })
        })
}

/// The file name or label, with an optional icon before it, the style's size.
///
/// Vue's title is one truncated line: the icon an inline `align-middle` box
/// with `me-1.5`, then the white space the template leaves before the text.
/// The icon's middle sits where `align-middle` puts it on Inter's line (measured
/// in Chrome for a 14px icon: its top 4.18px down a 20px line, 2.08px down a
/// 16px one, so its middle 11.18px and 9.08px down).
#[must_use]
fn code_block_title(p: CodeBlockProps, leading: Option<Icon>, title: impl Into<String>) -> Div {
    let t = use_theme();
    let d = div()
        .named("code-block-title")
        .display(Display::Flex)
        .align_items(Align::Start)
        .min_width(0.0)
        .font_family(FontFamily::INTER)
        .font_weight(500)
        .text_color(move || {
            t.color(if p.destructive() {
                ColorRole::Destructive
            } else {
                ColorRole::Foreground
            })
        });
    let design = use_design();
    let glyph = move || {
        if p.sm() {
            design.code_block().title_glyph_small
        } else {
            design.code_block().title_glyph
        }
    };
    let (d, middle) = if p.sm() {
        (d.text_size(12.0).line_height(16.0), 9.08)
    } else {
        (d.text_size(14.0).line_height(20.0), 11.18)
    };
    let title = title.into();
    match leading {
        Some(i) => d
            .child(
                icon(i)
                    .size(glyph)
                    .flex_shrink(0.0)
                    .margin_end(6.0)
                    .margin_top(move || middle - glyph() / 2.0),
            )
            .child(
                text(format!(" {title}"))
                    .truncate(true)
                    .nowrap(true)
                    .overflow_x(Overflow::Hidden)
                    .min_width(0.0),
            ),
        None => d.child(
            text(title)
                .truncate(true)
                .nowrap(true)
                .overflow_x(Overflow::Hidden)
                .min_width(0.0),
        ),
    }
}

/// The buttons at the end of the header.
#[must_use]
fn code_block_actions() -> Div {
    div()
        .named("code-block-actions")
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .gap(4.0)
        .margin_start(Length::Auto)
        .margin_y(-4.0)
        .margin_end(-6.0)
}

/// Buttons floating over the code's top-right corner, each on the page's
/// background with a faint ring so the code does not show through. Put it
/// after the content so it paints above. Vue shows them only while the block
/// is hovered or focused; `gui` has no hover state an ancestor passes to its
/// children, so they always show, as Vue does on touch screens.
///
/// The buttons are ghost buttons, as shadcn's are here (the copy button
/// is): their rest fill becomes the page's background, and over it they
/// keep a ghost button's hover fill and focus ring.
#[must_use]
fn code_block_floating_actions(p: CodeBlockProps, buttons: impl IntoIterator<Item = impl IntoElement>) -> Div {
    let inset = if p.sm() { 6.0 } else { 8.0 };
    div()
        .named("code-block-actions")
        .position(Position::Absolute)
        .top(inset)
        .right(inset)
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .gap(4.0)
        .children(buttons)
}

/// The controls offered by a code block's floating action row.
#[derive(Clone, Copy)]
pub struct FloatingCodeActions(());

impl FloatingCodeActions {
    /// An opaque ghost button, ready for its icon and click handler.
    pub fn button(self) -> Div {
        let t = use_theme();
        button(ButtonVariant::Ghost, ButtonSize::IconXs)
            .into_div()
            .with_interaction(|b, i| {
                b.background(move || {
                    if i.hovered() {
                        t.color(ColorRole::Accent)
                            .opacity(if t.scheme() == Scheme::Dark { 0.5 } else { 1.0 })
                    } else {
                        t.color(ColorRole::Background)
                    }
                })
                .ring(move || {
                    if i.focus_visible() {
                        Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.5))
                    } else {
                        Ring::new(1.0, t.color(ColorRole::Foreground).opacity(0.1))
                    }
                })
            })
    }

    /// A copy button with the floating action's fill and ring as its defaults.
    pub fn copy_button<M>(self, value: impl IntoValue<String, M>) -> CodeBlockCopyButton {
        copy_button(self.button(), value.into_value())
    }
}

/// How a line is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CodeBlockLineVariant {
    #[default]
    Default,
    /// A `+` in the gutter on a muted band.
    Added,
    /// A red `−` in the gutter on a red band.
    Removed,
    /// A muted band.
    Highlighted,
}

/// One line of code, its tokens, and how it is marked.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CodeBlockLine {
    pub tokens: Vec<HighlightedToken>,
    pub variant: CodeBlockLineVariant,
}

impl CodeBlockLine {
    /// A line of plain text, in the block's text colour.
    #[must_use]
    pub fn new(text: impl Into<String>, variant: CodeBlockLineVariant) -> Self {
        let content = text.into();
        let tokens = if content.is_empty() {
            Vec::new()
        } else {
            vec![HighlightedToken { content, colors: None }]
        };
        Self { tokens, variant }
    }

    /// A line of highlighted `tokens`.
    #[must_use]
    pub fn tokens(tokens: Vec<HighlightedToken>, variant: CodeBlockLineVariant) -> Self {
        Self { tokens, variant }
    }

    /// The line's text.
    #[must_use]
    pub fn text(&self) -> String {
        self.tokens.iter().map(|t| t.content.as_str()).collect()
    }
}

/// `code` as plain lines; a trailing newline does not make an empty last line.
#[must_use]
pub fn code_block_lines(code: &str) -> Vec<CodeBlockLine> {
    code.strip_suffix('\n')
        .unwrap_or(code)
        .split('\n')
        .map(|l| CodeBlockLine::new(l, CodeBlockLineVariant::Default))
        .collect()
}

/// How the code is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeBlockContentProps {
    /// Wrap long lines instead of scrolling sideways.
    pub wrap: bool,
    pub line_numbers: bool,
    /// The number of the first line.
    pub start_line: usize,
}

impl Default for CodeBlockContentProps {
    fn default() -> Self {
        Self {
            wrap: false,
            line_numbers: false,
            start_line: 1,
        }
    }
}

/// The code: `lines` in a monospaced grid that scrolls when it overflows
/// (give it `.max_height(…)` to cap its height).
#[must_use]
fn code_block_content(
    p: CodeBlockProps,
    c: CodeBlockContentProps,
    lines: impl IntoIterator<Item = CodeBlockLine>,
) -> Div {
    let t = use_theme();
    let design = use_design();
    let pad = move || p.inset(design);
    let columns = if c.line_numbers {
        vec![Track::Auto, Track::Fr(1.0)]
    } else {
        vec![Track::Fr(1.0)]
    };
    let cells = lines.into_iter().enumerate().flat_map(|(i, line)| {
        let number = c.line_numbers.then(|| c.start_line.saturating_add(i));
        line_cells(t, pad, c.wrap, number, line)
    });
    div()
        .named("code-block-content")
        .min_height(0.0)
        .min_width(0.0)
        .padding_x(pad)
        .padding_top(pad)
        .padding_bottom(pad)
        .font_family(FontFamily::GEIST_MONO)
        .line_height(LineHeight::Relative(1.625))
        // Code reads left to right in a right to left page (Vue's `dir="ltr"`).
        .direction(Direction::Ltr)
        .text_align(TextAlign::Start)
        .focusable()
        // Vue's `scrollbar-thin` under macOS's overlay scrollbars shows no
        // thumb at rest; the fade marks the overflow (`scroll-fade-x`,
        // `data-wrap:scroll-fade-y`).
        .scrollbar_hidden(true)
        .when(c.wrap, |d| {
            d.overflow_y(Overflow::Scroll)
                .overflow_x(Overflow::Hidden)
                .mask(ScrollFade {
                    axis: Axis::Vertical,
                    start: true,
                    end: true,
                    size: None,
                })
        })
        .when(!c.wrap, |d| {
            d.overflow(Overflow::Scroll).mask(ScrollFade {
                axis: Axis::Horizontal,
                start: true,
                end: true,
                size: None,
            })
        })
        .child(
            div()
                .named("code-block-code")
                .display(Display::Grid)
                .grid_columns(columns)
                .align_content(Justify::Start)
                .min_width(0.0)
                .children(cells),
        )
}

/// A line's grid cells: its number (when numbered) and its text, each
/// carrying the line's band so the band runs edge to edge (Vue's
/// `-mx-3 px-3` line on a subgrid).
fn line_cells(
    t: ThemeHandle,
    pad: impl Fn() -> f32 + Copy + 'static,
    wrap: bool,
    number: Option<usize>,
    line: CodeBlockLine,
) -> Vec<Div> {
    let band = move || match line.variant {
        CodeBlockLineVariant::Default => None,
        CodeBlockLineVariant::Added | CodeBlockLineVariant::Highlighted => Some(t.color(ColorRole::Muted)),
        CodeBlockLineVariant::Removed => Some(t.color(ColorRole::Destructive).opacity(0.1)),
    };
    let sign = match line.variant {
        CodeBlockLineVariant::Added => Some(("+", ColorRole::MutedForeground)),
        CodeBlockLineVariant::Removed => Some(("\u{2212}", ColorRole::Destructive)),
        CodeBlockLineVariant::Default | CodeBlockLineVariant::Highlighted => None,
    };
    let cell = || {
        div()
            .position(Position::Relative)
            .min_width(0.0)
            .when(line.variant != CodeBlockLineVariant::Default, |d| d.background(band))
    };
    let gutter = |d: Div| {
        d.when_some(sign, |d, (s, color)| {
            d.child(
                text(s)
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(4.0)
                    .text_color(move || t.color(color)),
            )
        })
    };
    // An empty line still holds a line's height.
    let empty = line.tokens.iter().all(|tk| tk.content.is_empty());
    let code = text(if empty { " " } else { "" })
        .spans(line.tokens.into_iter().map(|tk| {
            span(tk.content).when_some(tk.colors, |s, c| {
                s.text_color(move || if t.scheme() == Scheme::Dark { c.dark } else { c.light })
            })
        }))
        .when(!wrap, |e| e.nowrap(true));
    match number {
        // The number is Vue's `before:min-w-6 before:text-end`, the column gap
        // its `gap-x-3`: the minimum holds the number, not the band's padding.
        Some(n) => vec![
            gutter(
                cell()
                    .margin_left(move || -pad())
                    .padding_left(pad)
                    .padding_right(12.0)
                    .text_color(move || t.color(ColorRole::MutedForeground))
                    .child(
                        div()
                            .display(Display::Flex)
                            .justify_content(Justify::End)
                            .min_width(24.0)
                            .child(text(n.to_string())),
                    ),
            ),
            cell().margin_right(move || -pad()).padding_right(pad).child(code),
        ],
        None => vec![gutter(cell().margin_x(move || -pad()).padding_x(pad).child(code))],
    }
}

/// The row under the code (a caption, a "show more").
#[must_use]
fn code_block_footer(p: CodeBlockProps) -> Div {
    let t = use_theme();
    let design = use_design();
    div()
        .named("code-block-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_shrink(0.0)
        .min_width(0.0)
        .gap(8.0)
        .padding_x(move || p.inset(design))
        .padding_bottom(move || p.inset(design))
        .text_color(move || t.color(ColorRole::MutedForeground))
}

/// How long the copy button shows its check (Vue's `copiedDuring: 2000`).
const COPIED_FOR: Duration = Duration::from_secs(2);

/// What [`code_block_copy_button`] is given: the text it copies.
pub struct CodeBlockCopyButton {
    root: Div,
    value: Value<String>,
    disabled: Value<bool>,
}

/// A ghost icon button that copies `value`, showing a check for two seconds
/// once it has (its own state, as `CodeBlockCopyButton.vue`'s `useClipboard`).
#[must_use]
pub fn code_block_copy_button<M>(value: impl IntoValue<String, M>) -> CodeBlockCopyButton {
    copy_button(
        button(ButtonVariant::Ghost, ButtonSize::IconXs).into_div(),
        value.into_value(),
    )
}

fn copy_button(root: Div, value: Value<String>) -> CodeBlockCopyButton {
    CodeBlockCopyButton {
        root: root.named("code-block-copy-button"),
        value,
        disabled: Value::Fixed(false),
    }
}

impl Styled for CodeBlockCopyButton {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
    fn node_interaction(&self) -> Option<gui::Interaction> {
        self.root.node_interaction()
    }
}

impl IntoElement for CodeBlockCopyButton {
    fn into_element(self) -> gui::Element {
        let Self { root, value, disabled } = self;
        gui::component::once::component(move || {
            let copied = Signal::labeled("code-block copied", false);
            let reset: Signal<Option<TimerId>> = Signal::new(None);
            // The reset timer belongs to the instance: it is cancelled with it.
            let owner = gui::Scope::new();
            // "Copied" shows on the clipboard's answer (ADR-0028: an effect
            // with an outcome is confirm-then-act).
            let answer = gui::port(move |(wrote, ()): (gui::clipboard::Wrote, ())| {
                if wrote.is_err() {
                    return;
                }
                if let Some(timer) = reset.get_untracked() {
                    clock::cancel(timer);
                }
                copied.set(true);
                reset.set(Some(owner.run(|| clock::after(COPIED_FOR, move || copied.set(false)))));
            });
            let copy = move || {
                let words = match &value {
                    Value::Fixed(v) => v.clone(),
                    Value::Bound(f) => f(),
                };
                gui::clipboard::write(words, (), answer);
            };
            root.disabled(move || match &disabled {
                Value::Fixed(v) => *v,
                Value::Bound(f) => f(),
            })
            .child(gui::component::dynamic_view(
                move || copied.get(),
                |copied| icon(if *copied { Icon::Check } else { Icon::Copy }).size(12.0),
            ))
            .on_click(move |_| copy())
        })
        .into_element()
    }
}

impl CodeBlockCopyButton {
    /// Greyed and not pressable (a block still streaming).
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }
}
