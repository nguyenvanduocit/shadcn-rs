//! Bubble (`ui/bubble`): a chat bubble in seven variants, aligned to either
//! side, with reactions pinned to its edge.
//!
//! Vue styles `bubble-content` from its bubble's `data-variant` and
//! `data-align`; [`bubble`](fn@crate::bubble) gives its required content the enclosing [`BubbleProps`].

use gui::prelude::*;
use gui::style::Calc;
use gui::{Color, Div, div};

use crate::focus::StateLook;
use crate::theme::{ColorRole, ThemeHandle, use_theme};

/// Selects the visual treatment applied to the bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BubbleVariant {
    /// Uses a primary surface with primary-foreground text.
    #[default]
    Default,
    /// Uses secondary surface colours.
    Secondary,
    /// Uses a muted surface for lower emphasis.
    Muted,
    /// A soft tint of the primary colour.
    Tinted,
    /// Draws an outlined surface.
    Outline,
    /// No frame, full width: assistant text.
    Ghost,
    /// Uses the destructive theme colour to indicate danger.
    Destructive,
}

/// Which side of the thread a bubble sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BubbleAlign {
    /// Aligns the content to the inline start.
    #[default]
    Start,
    /// Aligns the content to the inline end.
    End,
}

/// What a bubble's content reads from it. In an end-aligned
/// [`crate::message()`] give the bubble [`BubbleAlign::End`]: Vue reads
/// that from the message.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BubbleProps {
    /// Visual treatment applied to the bubble.
    pub variant: BubbleVariant,
    /// Inline edge to which the bubble’s content aligns.
    pub align: BubbleAlign,
    /// Widest the bubble grows, as a fraction of its message's width. `None` keeps the variant's own: a ghost
    /// bubble spans the message, any other stops at 0.8.
    pub max_width: Option<f32>,
}

impl BubbleProps {
    setters!(const
        variant: BubbleVariant,
        align: BubbleAlign,
    );

    /// Set [`max_width`](Self::max_width) to `fraction` of the message's width.
    #[must_use]
    pub const fn max_width(mut self, fraction: f32) -> Self {
        self.max_width = Some(fraction);
        self
    }
}

/// A message bubble with its required content. A reaction belongs to this bubble.
///
/// ```compile_fail
/// let _ = shadcn::bubble(shadcn::BubbleProps::default());
/// ```
pub fn bubble(p: BubbleProps, content: impl IntoElement) -> Bubble {
    Bubble(bubble_node(p).child(bubble_content(p).child(content)))
}

/// A focusable bubble that activates a suggestion or command.
pub fn bubble_button(p: BubbleProps, content: impl IntoElement, click: impl Fn(&gui::ClickEvent) + 'static) -> Bubble {
    Bubble(bubble_node(p).child(bubble_content_button(p).child(content).on_click(click)))
}

/// A styled message surface that accepts caller content.
#[must_use]
pub struct Bubble(Div);

impl IntoElement for Bubble {
    fn into_element(self) -> gui::Element {
        self.0.into_element()
    }
}

impl Bubble {
    /// Attach a row of reactions at one corner.
    pub fn reactions(
        self,
        side: BubbleReactionsSide,
        align: BubbleAlign,
        items: impl IntoIterator<Item = impl IntoElement>,
    ) -> Self {
        Self(self.0.child(reactions(side, align).children(items)))
    }

    /// Attach a small button in the reaction pill.
    pub fn reaction_button(self, side: BubbleReactionsSide, align: BubbleAlign, control: impl IntoElement) -> Self {
        Self(self.0.child(reactions(side, align).padding(0.0).child(control)))
    }
}

fn bubble_node(p: BubbleProps) -> Div {
    let mut d = div()
        .named("bubble")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .min_width(0.0);
    let widest = p
        .max_width
        .unwrap_or(if p.variant == BubbleVariant::Ghost { 1.0 } else { 0.8 });
    d.style_mut().max_width = Length::Fraction(widest);
    match p.align {
        BubbleAlign::Start => d.align_self(Align::Start),
        BubbleAlign::End => d.align_self(Align::End),
    }
}

/// The bubble's body; add its text with `.child`.
#[must_use]
fn bubble_content(p: BubbleProps) -> Div {
    let design = crate::use_design();
    let t = use_theme();
    let d = div()
        .named("bubble-content")
        .transition(Properties::COLORS)
        .radius(move || t.corner(design.bubble().corner))
        .border(1.0)
        .border_color(Color::TRANSPARENT)
        .padding_x(move || design.bubble().padding[0])
        .padding_y(move || design.bubble().padding[1])
        .text_size(move || t.text(design.text().body).size)
        .line_height(LineHeight::Relative(1.625))
        .max_width(pct(100.0))
        .min_width(0.0)
        .overflow(Overflow::Hidden);
    let d = match p.align {
        BubbleAlign::Start => d.align_self(Align::Start),
        BubbleAlign::End => d.align_self(Align::End),
    };
    let variant = p.variant;
    d.background(move || background(variant, t))
        .when(variant == BubbleVariant::Outline, |d| {
            d.border_color(move || t.color(ColorRole::Border))
        })
        .when(variant == BubbleVariant::Ghost, |d| d.radius(0.0).padding(0.0))
        .when_some(
            match variant {
                BubbleVariant::Default => Some(ColorRole::PrimaryForeground),
                BubbleVariant::Secondary => Some(ColorRole::SecondaryForeground),
                BubbleVariant::Tinted => Some(ColorRole::Foreground),
                BubbleVariant::Destructive => Some(ColorRole::Destructive),
                _ => None,
            },
            |d, role| d.text_color(move || t.color(role)),
        )
}

/// A [`bubble_content`] that is a button (a suggestion, "show more"): it
/// takes focus and darkens on hover; give it `.on_click`.
#[must_use]
fn bubble_content_button(p: BubbleProps) -> Div {
    let t = use_theme();
    bubble_content(p)
        .focusable()
        .cursor(Cursor::Pointer)
        .text_align(TextAlign::Left)
        .with_interaction(|d, i| {
            d.background(move || {
                if i.hovered() {
                    hover_bg(p.variant, t)
                } else {
                    background(p.variant, t)
                }
            })
            .when(
                matches!(p.variant, BubbleVariant::Outline | BubbleVariant::Ghost),
                |d| d.text_color(move || i.hovered().then(|| t.color(ColorRole::Foreground))),
            )
            .bound_focus_ring(i, move || {
                if p.variant == BubbleVariant::Outline {
                    t.color(ColorRole::Border)
                } else {
                    Color::TRANSPARENT
                }
            })
        })
}

fn background(v: BubbleVariant, handle: ThemeHandle) -> Color {
    let t = handle.colors();
    match v {
        BubbleVariant::Default => t.primary,
        BubbleVariant::Secondary => t.secondary,
        BubbleVariant::Muted => t.muted,
        BubbleVariant::Tinted => Color::from(
            handle
                .palette()
                .primary
                .with_lightness(if t.dark { 0.3 } else { 0.93 })
                .with_chroma(|c| c * 0.4),
        ),
        BubbleVariant::Outline => t.background,
        BubbleVariant::Ghost => Color::TRANSPARENT,
        BubbleVariant::Destructive => t.destructive.opacity(if t.dark { 0.2 } else { 0.1 }),
    }
}

/// The hover background of a pressable bubble's content.
fn hover_bg(v: BubbleVariant, handle: ThemeHandle) -> Color {
    let t = handle.colors();
    match v {
        BubbleVariant::Default => t.primary.opacity(0.8),
        BubbleVariant::Secondary => t.foreground.opacity(0.05).over(t.secondary),
        BubbleVariant::Muted => t.foreground.opacity(0.05).over(t.muted),
        BubbleVariant::Tinted => handle
            .palette()
            .primary
            .with_lightness(if t.dark { 0.35 } else { 0.88 })
            .with_chroma(|c| c * 0.5)
            .into(),
        BubbleVariant::Outline => {
            if t.dark {
                t.input.opacity(0.3)
            } else {
                t.muted
            }
        }
        BubbleVariant::Ghost => {
            if t.dark {
                t.muted.opacity(0.5)
            } else {
                t.muted
            }
        }
        BubbleVariant::Destructive => t.destructive.opacity(if t.dark { 0.3 } else { 0.2 }),
    }
}

/// Bubbles from one sender, stacked.
#[must_use]
pub fn bubble_group() -> Div {
    div()
        .named("bubble-group")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .min_width(0.0)
}

/// Which edge of the bubble the reactions sit on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BubbleReactionsSide {
    /// Places the surface at the top edge.
    Top,
    /// Places the surface at the bottom edge.
    #[default]
    Bottom,
}

fn reactions(side: BubbleReactionsSide, align: BubbleAlign) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let d = div()
        .named("bubble-reactions")
        .position(Position::Absolute)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .gap(4.0)
        .padding_x(6.0)
        .padding_y(2.0)
        .radius(move || {
            if design.bubble().corner == crate::design::Corner::None {
                0.0
            } else {
                9999.0
            }
        })
        .ring(move || Ring::new(design.bubble().reaction_ring, t.color(ColorRole::Card)))
        .background(move || t.color(ColorRole::Muted))
        .provide_content(t.bind_text(move || crate::design::TextRole {
            leading: crate::design::Leading::Step,
            ..design.text().body
        }));
    let d = match side {
        BubbleReactionsSide::Top => d.top(0.0).translate_y(Calc::fraction(-0.75)),
        BubbleReactionsSide::Bottom => d.bottom(0.0).translate_y(Calc::fraction(0.75)),
    };
    match align {
        BubbleAlign::Start => d.left(12.0),
        BubbleAlign::End => d.right(12.0),
    }
}
