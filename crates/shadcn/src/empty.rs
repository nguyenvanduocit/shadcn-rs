//! Empty (`ui/empty`): what a place shows when it has nothing yet: a
//! picture, a title, a description and what to do about it.

use gui::prelude::*;
use gui::{Div, Icon, Span, Text, div, icon, text};

use crate::design::use_design;
use crate::theme::{ColorRole, Tone, use_theme};

/// The centred column. `md:p-12` applies: a native window is a desktop
/// viewport, past Tailwind's `md` breakpoint. Add `.border(1.0)` for the outline
/// look (`border border-dashed`).
#[must_use]
fn empty_node() -> Div {
    let t = use_theme();
    let d = use_design();
    // `flex w-full min-w-0 flex-1`; `cn-empty`'s `gap-4` is every style's.
    div()
        .named("empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .flex(Flex::grow(1.0))
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(16.0)
        .radius(move || t.corner(d.empty().corner))
        .border_color(t.bind_ink(Tone::role(ColorRole::Border)))
        .padding(move || d.density().empty)
        .text_wrap(WrapStyle::Balance)
        .text_align(TextAlign::Center)
}

#[must_use]
fn empty_header(parts: impl for<'s> FnOnce(EmptyHeader<'s>) -> EmptyHeader<'s>) -> Div {
    let design = use_design();
    gui::column(|lay| {
        let _ = parts(EmptyHeader { lay });
    })
    .named("empty-header")
    .max_width(384.0)
    .align_items(Align::Center)
    .gap(move || design.empty().header_gap)
    .text_align(TextAlign::Center)
}

/// Selects the visual treatment applied to the empty media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum EmptyMediaVariant {
    /// Bare (`bg-transparent`): an avatar, an image.
    #[default]
    Default,
    /// A muted tile holding an icon or a spinner.
    Icon,
}

/// The picture above the title. For a lucide icon on the tile use
/// [`empty_media_icon`], which sizes it as shadcn does.
#[must_use]
fn empty_media(variant: EmptyMediaVariant) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let d = div()
        .named("empty-media")
        .margin_bottom(8.0)
        .display(Display::Flex)
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center);
    match variant {
        EmptyMediaVariant::Default => d,
        EmptyMediaVariant::Icon => d
            .background(t.bind_ink(Tone::role(ColorRole::Muted)))
            .text_color(t.bind_ink(Tone::role(ColorRole::Foreground)))
            .size(move || design.empty().media)
            .radius(move || t.corner(design.empty().media_corner)),
    }
}

/// `icon_name` on the media tile, at `size-6`
/// (`[&_svg:not([class*='size-'])]:size-6`).
#[must_use]
fn empty_media_icon(icon_name: Icon) -> Div {
    let design = crate::use_design();
    empty_media(EmptyMediaVariant::Icon).child(icon(icon_name).size(move || design.empty().glyph))
}

#[must_use]
fn empty_title(title: impl Into<String>) -> Text {
    let design = use_design();
    let theme = use_theme();
    let role = move || design.empty().title;
    crate::theme::handle::role_label(title, role)
        .named("empty-title")
        .provide_content(theme.bind_text(role))
}

#[must_use]
fn empty_description(description: impl Into<String>) -> Text {
    let t = use_theme();
    let design = use_design();
    text(description)
        .named("empty-description")
        .margin_top(move || design.empty().description_top)
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .text_size(move || t.text(design.text().description).size)
        .line_height(LineHeight::Relative(1.625))
}

/// What to do about it: the actions under the header.
#[must_use]
fn empty_content() -> Div {
    let theme = use_theme();
    let design = use_design();
    div()
        .named("empty-content")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .max_width(384.0)
        .align_items(Align::Center)
        .gap(move || design.empty().content_gap)
        .text_wrap(WrapStyle::Balance)
        .provide_content(theme.bind_text(move || design.text().body))
}

use crate::base_parts::{Content, Parts, build};

/// The scope for the empty builder.
#[non_exhaustive]
pub struct EmptyScope;

/// The scope for the empty header builder.
pub struct EmptyHeader<'s> {
    lay: &'s mut gui::Lay<gui::layout::lay::kind::Column>,
}

/// The scope for the empty content builder.
#[non_exhaustive]
pub struct EmptyContentScope;

#[must_use]
/// Builds the component from its parent-scoped parts.
///
/// ```compile_fail
/// shadcn::empty(|empty| empty.content(|content| content.title("Wrong parent")));
/// ```
pub fn empty(parts: impl for<'s> FnOnce(Parts<'s, EmptyScope>) -> Parts<'s, EmptyScope>) -> Div {
    build(empty_node(), EmptyScope, parts)
}

impl Parts<'_, EmptyScope> {
    /// Groups the empty state’s media, title and explanation.
    pub fn header(self, parts: impl for<'s> FnOnce(EmptyHeader<'s>) -> EmptyHeader<'s>) -> Self {
        self.child(empty_header(parts))
    }
    /// Places supporting content or actions below the empty state’s heading.
    pub fn content(
        self,
        parts: impl for<'s> FnOnce(Parts<'s, EmptyContentScope>) -> Parts<'s, EmptyContentScope>,
    ) -> Self {
        let node = empty_content();
        self.child(build(node, EmptyContentScope, parts))
    }
}

impl EmptyHeader<'_> {
    /// Adds the supplied child at this position in the component.
    pub fn child(self, child: impl IntoElement) -> Self {
        self.lay.hug(child);
        self
    }

    /// Wraps the supplied header media in the selected visual treatment.
    pub fn media(
        self,
        variant: EmptyMediaVariant,
        parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
    ) -> Self {
        let node = empty_media(variant);
        self.child(build(node, Content, parts))
    }
    /// Places a glyph in the empty state’s icon media frame.
    pub fn media_icon(self, value: Icon) -> Self {
        self.child(empty_media_icon(value))
    }
    /// Adds the title using the component’s heading treatment.
    pub fn title(self, value: impl Into<String>) -> Self {
        self.child(empty_title(value))
    }
    /// Supplies secondary text describing the component.
    pub fn description(self, value: impl Into<String>) -> Self {
        self.description_with(value, |text| text)
    }

    /// Styles just the description, for example to limit its line length.
    pub fn description_with(self, value: impl Into<String>, style: impl FnOnce(Text) -> Text) -> Self {
        self.child(style(empty_description(value)))
    }
}

impl Parts<'_, EmptyContentScope> {
    /// Append a link to the description. Supply a span to configure its click handler.
    pub fn description_with_link(self, description: impl Into<String>, link: impl Into<Span>) -> Self {
        self.child(empty_description(description).span(link.into().underline(true).underline_offset(4.0)))
    }
}
