//! Code block (`ui/code-block`): monospaced code in a bordered box, with an
//! optional header (title, actions), numbered lines, added, removed and
//! highlighted lines, wrapping, and a copy button.
//!
//! Vue's `group-data-[size|variant]/code-block` and `has-[…]` selectors
//! become [`CodeBlockProps`], which every part takes. Each line is one
//! paragraph of tokens, coloured as Vue's `CodeBlockToken` paints Shiki's
//! in both colour schemes.

use std::rc::Rc;

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::prelude::*;
use gui::style::Ring;
use gui::value::{IntoValue, Value};
use gui::{Div, Icon, Interaction, Signal, Track, div, icon, span, text};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::design::{CodeBlockSurface, use_design};
use crate::syntax::{Highlighted, HighlightedToken};
use crate::theme::{ColorRole, Scheme, ThemeHandle, use_theme};

#[cfg(test)]
mod surface_tests {
    use super::*;
    use gui::style::Edges;

    #[test]
    fn mounted_code_blocks_follow_the_preset_surface_in_both_schemes() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                div()
                    .child(
                        code_block(
                            CodeBlockProps::default(),
                            CodeBlockContentProps::default(),
                            "first\nsecond\nthird",
                        )
                        .mark(|line, _| match line {
                            0 => CodeBlockLineVariant::Added,
                            1 => CodeBlockLineVariant::Highlighted,
                            _ => CodeBlockLineVariant::Removed,
                        }),
                    )
                    .child(code_block(
                        CodeBlockProps::default().variant(CodeBlockVariant::Destructive),
                        CodeBlockContentProps::default(),
                        "error",
                    ))
            },
            240,
            180,
            1.0,
        )?;
        scene.settle()?;
        let ids = |s: &gui::Scenario| {
            s.last()
                .walk()
                .filter(|n| n.name == Some("code-block"))
                .map(|n| n.id)
                .collect::<Vec<_>>()
        };
        let mounted = ids(&scene);
        let stats = gui::component::stats();
        for (preset, exterior) in [
            (crate::design::VEGA, false),
            (crate::design::RHEA, true),
            (crate::design::LUMA, true),
            (crate::design::VEGA, false),
        ] {
            scene.act(preset.name, || use_design().set(preset));
            for scheme in [Scheme::Light, Scheme::Dark] {
                scene.act("scheme", || use_theme().update(|t| t.mode = scheme.into()));
                scene.settle()?;
                let t = use_theme();
                let dark = scheme == Scheme::Dark;
                let normal_fill = if exterior {
                    Some(t.color(ColorRole::Muted))
                } else {
                    dark.then(|| t.color(ColorRole::Input).opacity(0.3))
                };
                let error = t.color(ColorRole::Destructive);
                let expected = [
                    (
                        normal_fill,
                        t.color(ColorRole::Foreground).opacity(if dark { 0.1 } else { 0.05 }),
                    ),
                    (
                        exterior.then(|| error.opacity(if dark { 0.1 } else { 0.05 })),
                        error.opacity(if dark { 0.2 } else { 0.15 }),
                    ),
                ];
                let blocks = scene.last().walk().filter(|n| n.name == Some("code-block"));
                for (node, (fill, ring)) in blocks.zip(expected) {
                    assert_eq!(node.look.border, Edges::all(if exterior { 0.0 } else { 1.0 }));
                    assert_eq!(node.look.background, fill);
                    assert_eq!(node.look.ring, exterior.then(|| Ring::new(1.0, ring)));
                }
                let band = if exterior {
                    t.color(ColorRole::Foreground).opacity(0.05)
                } else {
                    t.color(ColorRole::Muted)
                };
                let paints: Vec<_> = scene
                    .last()
                    .walk()
                    .filter(|n| n.name == Some("code-block-line"))
                    .take(3)
                    .map(|n| n.look.background)
                    .collect();
                assert_eq!(paints, [Some(band), Some(band), Some(error.opacity(0.1))]);
                assert_eq!(ids(&scene), mounted);
                assert_eq!(gui::component::stats(), stats);
            }
        }
        scene.act("Rhea in light", || {
            use_design().set(crate::design::RHEA);
            use_theme().update(|t| t.mode = Scheme::Light.into());
        });
        scene.settle()?;
        let rings = |s: &gui::Scenario| {
            s.last()
                .walk()
                .filter(|n| n.name == Some("code-block"))
                .map(|n| n.look.ring)
                .collect::<Vec<_>>()
        };
        let t = use_theme();
        let focused = Some(Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.3)));
        scene.press(gui::NamedKey::Tab, gui::Modifiers::default());
        scene.settle()?;
        assert_eq!(
            rings(&scene),
            [
                focused,
                Some(Ring::new(1.0, t.color(ColorRole::Destructive).opacity(0.15)))
            ]
        );
        scene.press(gui::NamedKey::Tab, gui::Modifiers::default());
        scene.settle()?;
        assert_eq!(
            rings(&scene),
            [
                Some(Ring::new(1.0, t.color(ColorRole::Foreground).opacity(0.05))),
                focused
            ]
        );
        scene.act("dark while focused", || {
            use_theme().update(|t| t.mode = Scheme::Dark.into())
        });
        scene.settle()?;
        assert_eq!(
            rings(&scene),
            [
                Some(Ring::new(1.0, t.color(ColorRole::Foreground).opacity(0.1))),
                Some(Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.3))),
            ]
        );
        assert_eq!(ids(&scene), mounted);
        assert_eq!(gui::component::stats(), stats);
        Ok(())
    }

    /// React's `<CodeBlockTitle><TerminalIcon />Terminal</CodeBlockTitle>`: JSX drops the
    /// line break between icon and text, so the only gap is the icon's `me-1.5`.
    #[test]
    fn an_icon_title_starts_its_text_at_the_icons_end_margin() -> Result<(), gui::ScenarioError> {
        use gui::inspect::OUTSIDE;
        use_design().set(crate::design::VEGA);
        let mut scene = gui::Scenario::measuring(
            || {
                code_block(
                    CodeBlockProps::default(),
                    CodeBlockContentProps::default(),
                    "$ pnpm test",
                )
                .header(Some(Icon::Terminal), "Terminal", Vec::<Div>::new())
                .build()
            },
            448,
            160,
            1.0,
        )?;
        scene.settle()?;
        let frame = scene.last();
        let glyph = frame
            .walk()
            .find(|n| {
                matches!(
                    n.content,
                    gui::layout::Content::Icon {
                        icon: Icon::Terminal,
                        ..
                    }
                )
            })
            .ok_or_else(|| gui::ScenarioError::TextNotFound("Terminal icon".to_owned()))?
            .bounds(OUTSIDE);
        let label = frame
            .walk()
            .find(|n| gui::inspect::find_text(std::slice::from_ref(*n), "Terminal").is_some())
            .ok_or_else(|| gui::ScenarioError::TextNotFound("Terminal".to_owned()))?
            .bounds(OUTSIDE);
        assert_eq!(glyph.width, 16.0);
        assert_eq!(label.x, glyph.x + glyph.width + 6.0);
        Ok(())
    }
}

/// Controls the border and foreground treatment of the code block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CodeBlockVariant {
    /// Use the ordinary border and foreground colours.
    #[default]
    Default,
    /// Error output: red border and text.
    Destructive,
}

/// Controls the code font size, line height and insets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CodeBlockSize {
    /// Use the standard text size and spacing.
    #[default]
    Default,
    /// Use compact text and spacing for dense panels.
    Sm,
}

/// What a code block's parts read from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CodeBlockProps {
    /// Visual treatment applied to the block and its parts.
    pub variant: CodeBlockVariant,
    /// Size shared by the code, header and footer.
    pub size: CodeBlockSize,
}

impl CodeBlockProps {
    /// Choose the border and foreground treatment for the block.
    #[must_use]
    pub const fn variant(mut self, variant: CodeBlockVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Choose the typography and spacing shared by the block's parts.
    #[must_use]
    pub const fn size(mut self, size: CodeBlockSize) -> Self {
        self.size = size;
        self
    }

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
    body_interaction: Interaction,
    source: Value<String>,
    content: CodeBlockContentProps,
    language: String,
    mark: Option<Marker>,
    body_styles: Vec<Box<dyn FnOnce(Div) -> Div + 'a>>,
    header: Option<Div>,
    footer: Option<Div>,
    floating: Option<Div>,
}

type Marker = Rc<dyn Fn(usize, &str) -> CodeBlockLineVariant>;

/// Display a fixed or changing source string. Editing a line preserves its mounted paragraph.
pub fn code_block<'a, M>(
    props: CodeBlockProps,
    content: CodeBlockContentProps,
    code: impl IntoValue<String, M>,
) -> CodeBlock<'a> {
    let body_interaction = Interaction::new();
    CodeBlock {
        props,
        root: block_node(props, body_interaction),
        body_interaction,
        source: code.into_value(),
        content,
        language: String::new(),
        mark: None,
        body_styles: Vec::new(),
        header: None,
        footer: None,
        floating: None,
    }
}

impl<'a> CodeBlock<'a> {
    /// Select a syntax grammar for the lifetime of the block. An unknown language displays plain text.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    /// Select each line's band from its zero-based index and current source text.
    pub fn mark(mut self, f: impl Fn(usize, &str) -> CodeBlockLineVariant + 'static) -> Self {
        self.mark = Some(Rc::new(f));
        self
    }

    /// Place a title, optional icon and ordered actions above the code.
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

    /// Add a footer using the scoped content builder.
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

    /// Assemble the header, scrollable code and footer in reading order.
    pub fn build(self) -> Div {
        let body = code_block_content(self.props, self.content, self.source, self.language, self.mark)
            .interaction(self.body_interaction)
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

fn block_node(p: CodeBlockProps, body: Interaction) -> Div {
    let t = use_theme();
    let design = use_design();
    let d = div()
        .named("code-block")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .overflow(Overflow::Hidden);
    let d = if p.sm() {
        d.text_size(12.0).line_height(16.0)
    } else {
        d.text_size(14.0).line_height(20.0)
    };
    crate::base_parts::frame(d, move |s| {
        let parts = design.code_block();
        let dark = t.scheme() == Scheme::Dark;
        let focused = body.focus_visible();
        let s = s
            .radius(t.corner(if p.sm() { parts.corner_small } else { parts.corner }))
            .text_color(t.color(if p.destructive() {
                ColorRole::Destructive
            } else {
                ColorRole::Foreground
            }));
        let (s, resting) = match (parts.surface, p.variant) {
            (CodeBlockSurface::Border, CodeBlockVariant::Default) => (
                s.border(1.0)
                    .border_color(t.color(if focused { ColorRole::Ring } else { ColorRole::Input }))
                    .background(dark.then(|| t.color(ColorRole::Input).opacity(0.3))),
                None,
            ),
            (CodeBlockSurface::Border, CodeBlockVariant::Destructive) => (
                s.border(1.0)
                    .border_color(t.color(ColorRole::Destructive).opacity(if dark { 0.4 } else { 0.3 })),
                None,
            ),
            (CodeBlockSurface::Ring, CodeBlockVariant::Default) => (
                s.background(t.color(ColorRole::Muted)),
                Some(Ring::new(
                    1.0,
                    t.color(ColorRole::Foreground).opacity(if dark { 0.1 } else { 0.05 }),
                )),
            ),
            (CodeBlockSurface::Ring, CodeBlockVariant::Destructive) => {
                let error = t.color(ColorRole::Destructive);
                (
                    s.background(error.opacity(if dark { 0.1 } else { 0.05 })),
                    Some(Ring::new(1.0, error.opacity(if dark { 0.2 } else { 0.15 }))),
                )
            }
        };
        s.ring(if focused {
            let focus = design.focus();
            Some(Ring::new(
                focus.ring,
                t.color(ColorRole::Ring).opacity(focus.ring_alpha),
            ))
        } else {
            resting
        })
    })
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
/// The icon has an end margin of 6px (`*:[svg]:me-1.5`), the only gap before the text.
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
        if p.sm() { 14.0 } else { design.code_block().title_glyph }
    };
    let metrics = move || {
        let role = if p.sm() {
            crate::design::TextRole::step(crate::theme::TextStep::Xs, 500)
        } else {
            design.text().body.leading(crate::design::Leading::Step)
        };
        t.text(role)
    };
    let middle = move || if metrics().size <= 12.0 { 9.08 } else { 11.18 };
    let d = d
        .text_size(move || metrics().size)
        .line_height(move || metrics().line_height);
    // React's `<TerminalIcon />` and the text on the next line meet with no space
    // (JSX drops whitespace that holds a line break): the icon's end margin is the gap.
    let title = title.into();
    d.when_some(leading, |d, i| {
        d.child(
            icon(i)
                .size(glyph)
                .flex_shrink(0.0)
                .margin_end(6.0)
                .margin_top(move || middle() - glyph() / 2.0),
        )
    })
    .child(
        text(title)
            .truncate(true)
            .nowrap(true)
            .overflow_x(Overflow::Hidden)
            .min_width(0.0),
    )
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
    let design = use_design();
    let inset = move || {
        if p.sm() {
            design.space().s2
        } else {
            design.code_block().action_inset
        }
    };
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
#[non_exhaustive]
pub enum CodeBlockLineVariant {
    /// Leave the line's background and gutter unmarked.
    #[default]
    Default,
    /// A `+` in the gutter on a muted band.
    Added,
    /// A red `−` in the gutter on a red band.
    Removed,
    /// A muted band.
    Highlighted,
}

/// How the code is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CodeBlockContentProps {
    /// Wrap long lines instead of scrolling sideways.
    pub wrap: bool,
    /// Show the source line number in a separate gutter.
    pub line_numbers: bool,
    /// The number of the first line.
    pub start_line: usize,
}

impl CodeBlockContentProps {
    /// Wrap long lines within the available width.
    #[must_use]
    pub const fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Show a numbered gutter alongside the source.
    #[must_use]
    pub const fn line_numbers(mut self, line_numbers: bool) -> Self {
        self.line_numbers = line_numbers;
        self
    }

    /// Use this number for the first line in the gutter.
    #[must_use]
    pub const fn start_line(mut self, start_line: usize) -> Self {
        self.start_line = start_line;
        self
    }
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
    source: Value<String>,
    language: String,
    mark: Option<Marker>,
) -> Div {
    let t = use_theme();
    let design = use_design();
    let pad = move || p.inset(design);
    let lines = gui::component::once::component(move || {
        let owner = gui::Scope::new();
        let store = gui::engine::WorldRefCell::new("code block lines", LineStore::new(&language));
        let rows = Signal::new(Vec::new());
        #[cfg(feature = "testing")]
        let measured = Signal::labeled("code block lines retokenized", 0_usize);
        gui::Effect::new(move || {
            let code = match &source {
                Value::Fixed(s) => std::borrow::Cow::Borrowed(s.as_str()),
                Value::Bound(read) => std::borrow::Cow::Owned(read()),
            };
            let count = owner.run(|| store.with_mut(|store| store.update(&code, rows)));
            #[cfg(feature = "testing")]
            measured.set(count);
            #[cfg(not(feature = "testing"))]
            let _ = count;
        });
        let digits = c.line_numbers.then(|| {
            gui::Computed::new(move || {
                rows.with(|rows| {
                    c.start_line
                        .saturating_add(rows.len().saturating_sub(1))
                        .to_string()
                        .len()
                })
            })
        });
        gui::component::each(
            move || rows.get(),
            |(i, _)| *i,
            move |row| {
                let (i, data) = row.item_untracked();
                line_view(t, pad, c, i, data, mark.clone(), digits)
            },
        )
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
                .mask(ScrollFade::new(Axis::Vertical))
        })
        .when(!c.wrap, |d| {
            d.display(Display::Flex)
                .align_items(Align::Start)
                .overflow(Overflow::Scroll)
                .mask(ScrollFade::new(Axis::Horizontal))
        })
        .child(
            div()
                .named("code-block-code")
                .selection_lines()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_content(Justify::Start)
                .min_width(0.0)
                // The unwrapped code fills its viewport and grows to its longest line.
                .when(!c.wrap, |code| code.flex_shrink(0.0).min_width(pct(100.0)))
                .child(lines),
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineData {
    text: Signal<Rc<str>>,
    tokens: Signal<Rc<Vec<HighlightedToken>>>,
}

struct Line {
    text: Rc<str>,
    tokens: Rc<Vec<HighlightedToken>>,
    data: LineData,
}

/// The source's lines, each with the signals its row reads.
pub(crate) struct LineStore {
    source: Highlighted,
    lines: Vec<Line>,
}

impl LineStore {
    pub(crate) fn new(language: &str) -> Self {
        Self {
            source: Highlighted::new(Some(language)),
            lines: Vec::new(),
        }
    }

    /// Show `code`, and count the lines tokenized for it.
    pub(crate) fn update(&mut self, code: &str, rows: Signal<Vec<(usize, LineData)>>) -> usize {
        self.source.set_text(code.strip_suffix('\n').unwrap_or(code));
        let count = self.source.tokenize(usize::MAX);
        let previous_len = self.lines.len();
        for (i, (text, tokens)) in self.source.lines().enumerate() {
            if let Some(line) = self.lines.get_mut(i) {
                if line.text != *text {
                    line.text = Rc::clone(text);
                    line.data.text.set(Rc::clone(text));
                }
                if !Rc::ptr_eq(&line.tokens, tokens) {
                    line.tokens = Rc::clone(tokens);
                    line.data.tokens.set(Rc::clone(tokens));
                }
            } else {
                self.lines.push(Line {
                    text: Rc::clone(text),
                    tokens: Rc::clone(tokens),
                    data: LineData {
                        text: Signal::new(Rc::clone(text)),
                        tokens: Signal::new(Rc::clone(tokens)),
                    },
                });
            }
        }
        let len = self.source.lines().len();
        if previous_len != len {
            for line in self.lines.drain(len..) {
                line.data.text.dispose();
                line.data.tokens.dispose();
            }
            rows.set(self.lines.iter().enumerate().map(|(i, line)| (i, line.data)).collect());
        }
        count
    }

    /// The tokens each row shows.
    #[cfg(test)]
    pub(crate) fn shown(&self) -> Vec<Vec<HighlightedToken>> {
        self.lines
            .iter()
            .map(|line| line.data.tokens.get_untracked().as_ref().clone())
            .collect()
    }
}

fn line_view(
    t: ThemeHandle,
    pad: impl Fn() -> f32 + Copy + 'static,
    c: CodeBlockContentProps,
    index: usize,
    data: LineData,
    mark: Option<Marker>,
    digits: Option<gui::Computed<usize>>,
) -> Div {
    let code = gui::text_spans(move || {
        data.tokens.with(|tokens| {
            if tokens.iter().all(|tk| tk.content.is_empty()) {
                return vec![span(" ")];
            }
            tokens
                .iter()
                .map(|tk| {
                    span(tk.content.clone()).when_some(tk.colors, |s, colors| {
                        s.text_color(if t.scheme() == Scheme::Dark {
                            colors.dark
                        } else {
                            colors.light
                        })
                    })
                })
                .collect()
        })
    })
    .when(!c.wrap, |e| e.nowrap(true));
    let mut line = div()
        .named("code-block-line")
        .position(Position::Relative)
        .min_width(0.0)
        .margin_x(move || -pad())
        .padding_x(pad);
    if let Some(mark) = mark {
        let design = use_design();
        let variant = gui::Computed::new(move || data.text.with(|s| mark(index, s)));
        line = line
            .background(move || match variant.get() {
                CodeBlockLineVariant::Default => None,
                CodeBlockLineVariant::Added | CodeBlockLineVariant::Highlighted => {
                    Some(match design.code_block().surface {
                        CodeBlockSurface::Border => t.color(ColorRole::Muted),
                        CodeBlockSurface::Ring => t.color(ColorRole::Foreground).opacity(0.05),
                    })
                }
                CodeBlockLineVariant::Removed => Some(t.color(ColorRole::Destructive).opacity(0.1)),
            })
            .child(
                div()
                    .selectable(false)
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(4.0)
                    .child(gui::text_spans(move || match variant.get() {
                        CodeBlockLineVariant::Added => vec![span("+").text_color(t.color(ColorRole::MutedForeground))],
                        CodeBlockLineVariant::Removed => vec![span("−").text_color(t.color(ColorRole::Destructive))],
                        _ => Vec::new(),
                    })),
            );
    }
    if let Some(digits) = digits {
        let number = c.start_line.saturating_add(index);
        line = line
            .display(Display::Grid)
            .grid_columns(vec![Track::Auto, Track::Fr(1.0)])
            .child(
                div()
                    .selectable(false)
                    .min_width(24.0)
                    .margin_right(12.0)
                    .text_align(TextAlign::End)
                    .text_color(move || t.color(ColorRole::MutedForeground))
                    .child(gui::text_bound(move || {
                        format!("{number: >width$}", width = digits.get())
                    })),
            );
    }
    line.child(code)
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
