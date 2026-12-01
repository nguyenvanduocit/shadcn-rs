//! Item (`ui/item`): a row of media, content and actions, alone or in a group.

use gui::prelude::*;
use gui::{Color, Div, div, text};

use crate::focus::StateLook;
use crate::separator::{Orientation, separator};
use crate::theme::{ColorRole, Tone, use_theme};

/// Selects the visual treatment applied to the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ItemVariant {
    /// Uses the preset’s standard item treatment.
    #[default]
    Default,
    /// Draws an outlined surface.
    Outline,
    /// Uses a muted surface for lower emphasis.
    Muted,
}

/// Selects the dimensions used to lay out the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ItemSize {
    /// Uses the standard control dimensions.
    #[default]
    Default,
    /// Uses the small size from the component’s scale.
    Sm,
}

/// Selects the visual treatment applied to the item media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ItemMediaVariant {
    /// Uses the preset’s standard item media treatment.
    #[default]
    Default,
    /// An icon with a default size of 16 pixels.
    Icon,
    /// A rounded square cropping an image.
    Image,
}

/// An item: put [`item_media`], [`item_content`] and [`item_actions`] in it.
#[must_use]
fn item_node(variant: ItemVariant, size: ItemSize) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let d = div()
        .named("item")
        .transition(Properties::COLORS)
        .duration_ms(100.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .border(1.0)
        .border_color(Color::TRANSPARENT)
        .text_size(14.0)
        .line_height(20.0)
        .radius(move || t.corner(design.item()))
        .flex_wrap(true);
    let d = match variant {
        ItemVariant::Default => d,
        ItemVariant::Outline => d.border_color(t.bind_ink(Tone::role(ColorRole::Border))),
        ItemVariant::Muted => d.background(move || t.color(ColorRole::Muted).opacity(0.5)),
    };
    let d = d.with_interaction(|d, i| {
        d.bound_focus_ring(i, move || {
            if variant == ItemVariant::Outline {
                t.color(ColorRole::Border)
            } else {
                Color::TRANSPARENT
            }
        })
    });
    // `cn-item-size-default`: `gap-3.5 px-4 py-3.5`; `cn-item-size-sm`:
    // `gap-2.5 px-3 py-2.5` (style-vega.css:679-685).
    match size {
        ItemSize::Default => d.padding_y(14.0).padding_x(16.0).gap(14.0),
        ItemSize::Sm => d.padding_y(10.0).padding_x(12.0).gap(10.0),
    }
}

/// An item that is a link (`as-child` on an `<a>`): focusable, tinted on
/// hover; add where it goes with `.on_click`.
#[must_use]
fn item_link_node(variant: ItemVariant, size: ItemSize) -> Div {
    let t = use_theme();
    item_node(variant, size)
        .cursor(Cursor::Pointer)
        .focusable()
        .with_interaction(|d, i| {
            d.background(move || {
                if i.hovered() {
                    Some(t.color(ColorRole::Accent).opacity(0.5))
                } else {
                    (variant == ItemVariant::Muted).then(|| t.color(ColorRole::Muted).opacity(0.5))
                }
            })
        })
}

/// The icon, avatar or image at the start of an item of `size`.
#[must_use]
fn item_media(variant: ItemMediaVariant, size: ItemSize) -> Div {
    let d = div()
        .named("item-media")
        .display(Display::Flex)
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(8.0);
    match variant {
        ItemMediaVariant::Default => d,
        // `cn-item-media-variant-icon`: `[&_svg:not([class*=size-])]:size-4`, no box
        // (style-vega.css:699-701).
        ItemMediaVariant::Icon => d.icon_size(16.0),
        // `cn-item-media-variant-image`: `size-10 overflow-hidden rounded-sm
        // group-data-[size=sm]/item:size-8` (style-vega.css:703-705).
        ItemMediaVariant::Image => d
            .size(match size {
                ItemSize::Default => 40.0,
                ItemSize::Sm => 32.0,
            })
            .radius(6.0)
            .overflow(Overflow::Hidden),
    }
}

/// The media of an item whose content has an [`item_description`]
/// (`group-has-[[data-slot=item-description]]/item:self-start
/// translate-y-0.5`): at the top, beside the title, not centred on the
/// taller title-and-description column. The item cannot see what its
/// children hold, so its caller picks this over [`item_media`].
#[must_use]
fn item_media_described(variant: ItemMediaVariant, size: ItemSize) -> Div {
    item_media(variant, size)
        .align_self(Align::Start)
        .position(Position::Relative)
        .top(2.0)
}

/// Title and description, taking the free width.
#[must_use]
fn item_content() -> Div {
    div()
        .named("item-content")
        .display(Display::Flex)
        .flex(Flex::grow(1.0))
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
}

/// The title: words, or a [`gui::Text`] with styled spans; add a badge
/// beside it with `.child`.
#[must_use]
fn item_title(title: impl IntoElement) -> Div {
    // `w-fit` in the content column: as wide as its text, not stretched.
    div()
        .named("item-title")
        .display(Display::Flex)
        .align_self(Align::Start)
        .align_items(Align::Center)
        .gap(8.0)
        .text_size(14.0)
        .line_height(20.0)
        .line_height(LineHeight::Relative(1.375))
        .font_weight(500)
        .child(title)
}

/// Up to two lines of muted text under the title.
#[must_use]
fn item_description(description: impl Into<String>) -> impl IntoElement {
    let t = use_theme();
    text(description)
        .named("item-description")
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .line_clamp(2)
        .text_size(14.0)
        .line_height(20.0)
        .line_height(LineHeight::Relative(1.5))
        .font_weight(400)
}

/// Buttons at the end of an item.
#[must_use]
fn item_actions() -> Div {
    div()
        .named("item-actions")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
}

/// A full-width row above the rest of the item.
#[must_use]
fn item_header() -> Div {
    div()
        .named("item-header")
        .display(Display::Flex)
        .flex_basis(gui::Length::Fraction(1.0))
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(8.0)
}

/// A full-width row below the rest of the item.
#[must_use]
fn item_footer() -> Div {
    div()
        .named("item-footer")
        .display(Display::Flex)
        .flex_basis(gui::Length::Fraction(1.0))
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(8.0)
}

/// A list of items, `gap-4` apart (`cn-item-group`, style-vega.css:731-733).
#[must_use]
fn item_group_node() -> Div {
    div()
        .named("item-group")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
}

/// The rule between items in a group: `my-2` (`cn-item-separator`,
/// style-vega.css:735-737).
#[must_use]
fn item_separator() -> Div {
    separator(Orientation::Horizontal).named("item-separator").margin_y(8.0)
}

use crate::base_parts::{Content, Parts, build};

/// The scope for the item builder.
pub struct ItemScope(ItemSize);

/// The scope for the item content builder.
#[non_exhaustive]
pub struct ItemContentScope;

/// The scope for the item group builder.
#[non_exhaustive]
pub struct ItemGroupScope;

#[must_use]
/// Builds the component from its parent-scoped parts.
///
/// ```compile_fail
/// shadcn::item(shadcn::ItemVariant::Default, shadcn::ItemSize::Sm, |item| item.content(|content| content.actions(|actions| actions)));
/// ```
pub fn item(
    variant: ItemVariant,
    size: ItemSize,
    parts: impl for<'s> FnOnce(Parts<'s, ItemScope>) -> Parts<'s, ItemScope>,
) -> Div {
    build(item_node(variant, size), ItemScope(size), parts)
}

/// Builds the interactive link form of the item with the chosen size and visual variant.
#[must_use]
pub fn item_link(
    variant: ItemVariant,
    size: ItemSize,
    parts: impl for<'s> FnOnce(Parts<'s, ItemScope>) -> Parts<'s, ItemScope>,
) -> Div {
    build(item_link_node(variant, size), ItemScope(size), parts)
}

/// Arranges related item rows and separators in one group.
#[must_use]
pub fn item_group(parts: impl for<'s> FnOnce(Parts<'s, ItemGroupScope>) -> Parts<'s, ItemGroupScope>) -> Div {
    build(item_group_node(), ItemGroupScope, parts)
}

impl Parts<'_, ItemScope> {
    /// Adds the leading media slot with the chosen frame for icons, images or arbitrary content.
    pub fn media(
        self,
        variant: ItemMediaVariant,
        parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
    ) -> Self {
        let node = item_media(variant, self.kind.0);
        self.child(build(node, Content, parts))
    }
    /// Places media beside an item that includes supporting text.
    pub fn media_described(
        self,
        variant: ItemMediaVariant,
        parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
    ) -> Self {
        let node = item_media_described(variant, self.kind.0);
        self.child(build(node, Content, parts))
    }
    /// Groups the title and supporting description within the row’s main content area.
    pub fn content(
        self,
        parts: impl for<'s> FnOnce(Parts<'s, ItemContentScope>) -> Parts<'s, ItemContentScope>,
    ) -> Self {
        let node = item_content();
        self.child(build(node, ItemContentScope, parts))
    }
    /// Places auxiliary controls in the row’s action area.
    pub fn actions(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = item_actions();
        self.child(build(node, Content, parts))
    }
    /// Adds a header region above the row’s main content.
    pub fn header(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = item_header();
        self.child(build(node, Content, parts))
    }
    /// Adds the footer content below the main body.
    pub fn footer(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = item_footer();
        self.child(build(node, Content, parts))
    }
}

impl Parts<'_, ItemContentScope> {
    /// Adds the title using the component’s heading treatment.
    pub fn title(self, value: impl IntoElement) -> Self {
        self.child(item_title(value))
    }
    /// Supplies secondary text describing the component.
    pub fn description(self, value: impl Into<String>) -> Self {
        self.child(item_description(value))
    }
    /// Places additional inline content alongside the supplied title.
    pub fn title_with(
        self,
        title: impl IntoElement,
        parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
    ) -> Self {
        self.child(build(item_title(title), Content, parts))
    }
}

impl Parts<'_, ItemGroupScope> {
    /// Inserts a divider between entries in the item group.
    pub fn separator(self) -> Self {
        self.child(item_separator())
    }
}
