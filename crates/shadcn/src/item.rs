//! Item (`ui/item`): a row of media, content and actions, alone or in a group.

use gui::Preset;
use gui::prelude::*;
use gui::{Color, Div, Text, div, text};
use std::rc::Rc;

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
    /// Uses the extra-small insets, content gap and description type step.
    Xs,
}

// Geometry and typography share the lifetime of the enclosing design and theme.
// A nested theme can change fonts or radii independently of the selected design.
pub(crate) struct ItemStyles {
    frame: Preset,
    default: Preset,
    small: Preset,
    xs: Preset,
    xs_content: Preset,
    title: Preset,
    description: Preset,
    xs_description: Preset,
    image: Preset,
    xs_image: Preset,
}

impl ItemStyles {
    fn new(t: crate::ThemeHandle, d: crate::DesignHandle) -> Self {
        let description = |xs| {
            let role = move || {
                let body = d.text().body;
                if xs {
                    body.size(crate::design::TextSize::Step(d.item_xs().description_size))
                } else {
                    body
                }
            };
            Preset::new(|s| {
                s.text_size(move || t.text(role()).size)
                    .line_height(move || t.text(role().leading(d.item_description_leading())).line_height)
            })
        };
        Self {
            frame: Preset::new(|s| {
                s.provide_content(t.bind_text(move || d.text().body))
                    .radius(move || t.corner(d.item()))
            }),
            default: Preset::new(|s| {
                s.padding_y(move || d.density().table.item[1])
                    .padding_x(move || d.density().table.item[0])
                    .gap(move || d.density().table.item[1])
            }),
            small: Preset::new(|s| {
                s.padding_y(move || d.item_small_padding())
                    .padding_x(move || d.item_small_padding() + 2.0)
                    .gap(move || d.item_small_gap())
            }),
            xs: Preset::new(|s| {
                s.padding_y(move || d.item_xs().inset_y)
                    .padding_x(move || d.item_xs().inset_y + 2.0)
                    .gap(move || d.item_xs().gap)
            }),
            xs_content: Preset::new(|s| s.gap(move || d.item_xs().content_gap)),
            title: Preset::new(|s| s.provide_content(t.bind_text(move || d.item_title()))),
            description: description(false),
            xs_description: description(true),
            image: Preset::new(|s| s.radius(move || t.corner(d.item_image_corner()))),
            xs_image: Preset::new(|s| s.radius(move || t.corner(smaller_image_corner(d.item_image_corner())))),
        }
    }

    pub(crate) fn provide(t: crate::ThemeHandle, d: crate::DesignHandle) {
        gui::provide(Rc::new(Self::new(t, d)));
    }

    fn current() -> Rc<Self> {
        gui::use_context::<Rc<Self>>().unwrap_or_else(|| DEFAULT_ITEM_STYLES.with(Rc::clone))
    }
}

gui::engine_local! {
    [Shared("presets over the provider-free theme and design handles")]
    static DEFAULT_ITEM_STYLES: Rc<ItemStyles> = gui::detached(|| Rc::new(ItemStyles::new(
        crate::theme::ThemeHandle::provider_free(),
        crate::design::DesignHandle::provider_free(),
    )));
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
fn item_node(variant: ItemVariant, size: ItemSize, placement: ItemPlacement) -> Div {
    let t = use_theme();
    let styles = ItemStyles::current();
    let d = div()
        .named("item")
        .transition(Properties::COLORS)
        .duration_ms(100.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .border(1.0)
        .border_color(Color::TRANSPARENT)
        .preset(&styles.frame)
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
    let d = d.preset(match size {
        ItemSize::Default => &styles.default,
        ItemSize::Sm => &styles.small,
        ItemSize::Xs => &styles.xs,
    });
    if placement == ItemPlacement::Dropdown && size == ItemSize::Xs {
        d.padding(0.0)
    } else {
        d
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemPlacement {
    Standalone,
    Dropdown,
}

/// An item that is a link (`as-child` on an `<a>`): focusable, tinted on
/// hover; add where it goes with `.on_click`.
#[must_use]
fn item_link_node(variant: ItemVariant, size: ItemSize) -> Div {
    let t = use_theme();
    item_node(variant, size, ItemPlacement::Standalone)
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
    let styles = ItemStyles::current();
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
                ItemSize::Xs => 24.0,
            })
            .preset(if size == ItemSize::Xs {
                &styles.xs_image
            } else {
                &styles.image
            })
            .overflow(Overflow::Hidden),
    }
}

fn smaller_image_corner(corner: crate::design::Corner) -> crate::design::Corner {
    use crate::design::Corner;
    use crate::theme::RadiusStep::*;
    let down = |step| match step {
        Sm | Md => Sm,
        Lg => Md,
        Xl => Lg,
        Xl2 => Xl,
        Xl3 => Xl2,
        Xl4 => Xl3,
    };
    match corner {
        Corner::Step(step) => Corner::Step(down(step)),
        Corner::Plus(step, offset) => Corner::Plus(down(step), offset),
        Corner::Capped(step, cap) => Corner::Capped(down(step), cap),
        fixed => fixed,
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
fn item_content(size: ItemSize) -> Div {
    let node = div()
        .named("item-content")
        .display(Display::Flex)
        .flex(Flex::grow(1.0))
        .flex_direction(FlexDirection::Column);
    if size == ItemSize::Xs {
        node.preset(&ItemStyles::current().xs_content)
    } else {
        node.gap(4.0)
    }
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
        .preset(&ItemStyles::current().title)
        .child(title)
}

/// Up to two lines of muted text under the title.
#[must_use]
fn item_description(description: impl Into<String>, size: ItemSize) -> Text {
    let styles = ItemStyles::current();
    let t = use_theme();
    text(description)
        .named("item-description")
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .line_clamp(2)
        .preset(if size == ItemSize::Xs {
            &styles.xs_description
        } else {
            &styles.description
        })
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
pub struct ItemContentScope(ItemSize);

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
    item_at(variant, size, ItemPlacement::Standalone, parts)
}

pub(crate) fn item_at(
    variant: ItemVariant,
    size: ItemSize,
    placement: ItemPlacement,
    parts: impl for<'s> FnOnce(Parts<'s, ItemScope>) -> Parts<'s, ItemScope>,
) -> Div {
    build(item_node(variant, size, placement), ItemScope(size), parts)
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
        let size = self.kind.0;
        self.child(build(item_content(size), ItemContentScope(size), parts))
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
        self.description_with(value, |text| text)
    }
    /// Styles the description after applying the item's size and text role.
    pub fn description_with(self, value: impl Into<String>, style: impl FnOnce(Text) -> Text) -> Self {
        let size = self.kind.0;
        self.child(style(item_description(value, size)))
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
