//! Breadcrumb (`ui/breadcrumb`): the path to the current page, as links
//! between chevrons.

use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Icon, div, icon, text, text_bound};

use crate::part::Brand;
use crate::theme::{ColorRole, use_theme};

/// List items and separators belong to the trail that creates them.
#[derive(Clone, Copy)]
pub struct BreadcrumbCx<'s>(Brand<'s>);

/// Accumulates a wrapping trail of items from one breadcrumb scope.
pub struct BreadcrumbList<'s>(Div, Brand<'s>);
/// Holds content or a separator belonging to one breadcrumb trail.
pub struct BreadcrumbItem<'s>(Div, Brand<'s>);

/// Constructs a navigation trail from a list belonging to this breadcrumb scope.
pub fn breadcrumb(
    build: impl for<'s> FnOnce(BreadcrumbCx<'s>) -> BreadcrumbList<'s> + Clone + 'static,
) -> gui::ComponentElement {
    gui::component::once::component(move || {
        let trail = build(BreadcrumbCx(Default::default()));
        div()
            .named("breadcrumb")
            .role(gui::Role::Navigation)
            .aria_label("Breadcrumb")
            .child(trail.0)
    })
}

impl<'s> BreadcrumbCx<'s> {
    /// Arranges trail entries in a wrapping row with muted-foreground text.
    pub fn list(self) -> BreadcrumbList<'s> {
        let theme = use_theme();
        let design = crate::use_design();
        // A long trail wraps at item boundaries.
        BreadcrumbList(
            div()
                .named("breadcrumb-list")
                .role(gui::Role::List)
                .text_color(move || theme.color(ColorRole::MutedForeground))
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(move || design.density().breadcrumb_gap)
                .text_size(move || theme.text(design.text().body).size)
                .line_height(move || theme.text(design.text().body).line_height),
            self.0,
        )
    }

    /// Creates a trail entry that can hold a link or current-page label.
    pub fn item(self) -> BreadcrumbItem<'s> {
        let design = crate::use_design();
        BreadcrumbItem(
            div()
                .named("breadcrumb-item")
                .role(gui::Role::ListItem)
                .display(Display::Flex)
                .inline(true)
                .align_items(Align::Center)
                .gap(move || design.density().breadcrumb_item_gap),
            self.0,
        )
    }

    /// Creates a right-chevron divider between trail entries.
    pub fn separator(self) -> BreadcrumbItem<'s> {
        self.separator_of(Icon::ChevronRight)
    }
    /// Creates a trail separator using the supplied glyph.
    pub fn separator_of(self, glyph: Icon) -> BreadcrumbItem<'s> {
        BreadcrumbItem(separator(glyph), self.0)
    }
}

impl<'s> BreadcrumbList<'s> {
    /// Adds the supplied child at this position in the component.
    pub fn child(self, item: BreadcrumbItem<'s>) -> Self {
        Self(self.0.child(item.0), self.1)
    }
}

impl BreadcrumbItem<'_> {
    /// Adds the supplied child at this position in the component.
    pub fn child(self, content: impl IntoElement) -> Self {
        Self(self.0.child(content), self.1)
    }
    /// Appends the supplied separator glyph after the item content.
    pub fn with_separator(self, glyph: Icon) -> Self {
        self.child(separator(glyph))
    }
}

fn separator(glyph: Icon) -> Div {
    div()
        .named("breadcrumb-separator")
        .display(Display::Flex)
        .child(icon(glyph).size(14.0))
}

fn label<M>(value: impl IntoValue<String, M>) -> gui::Text {
    match value.into_value() {
        Value::Fixed(title) => text(title),
        Value::Bound(read) => text_bound(move || read()),
    }
}

/// Builds the breadcrumb link from the supplied value. Reads `Foreground` from the theme.
pub fn breadcrumb_link<M>(title: impl IntoValue<String, M>) -> Div {
    let theme = use_theme();
    div()
        .named("breadcrumb-link")
        .role(gui::Role::Link)
        .transition(Properties::COLORS)
        .cursor(Cursor::Pointer)
        .focusable()
        .with_interaction(|d, i| d.text_color(move || i.hovered().then(|| theme.color(ColorRole::Foreground))))
        .child(label(title))
}

/// The current page announced by the trail.
pub fn breadcrumb_page<M>(title: impl IntoValue<String, M>) -> Div {
    let theme = use_theme();
    div()
        .named("breadcrumb-page")
        .aria_current(gui::AriaCurrent::Page)
        .text_color(move || theme.color(ColorRole::Foreground))
        .font_weight(400)
        .child(label(title))
}

/// Collapsed items, shown as `…`.
#[must_use]
pub fn breadcrumb_ellipsis() -> Div {
    div()
        .named("breadcrumb-ellipsis")
        .display(Display::Flex)
        // vega `cn-breadcrumb-ellipsis`: `size-5 [&>svg]:size-4` (style-vega.css:140).
        .size(20.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(icon(Icon::Ellipsis).size(16.0))
}
