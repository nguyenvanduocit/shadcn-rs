//! Card (`ui/card`): a bordered surface with header, title, description,
//! action, content and footer slots.

use gui::prelude::*;
use gui::{Div, IntoElement, Track, div, text};

use crate::design::use_design;
use crate::theme::{ColorRole, Tone, use_theme};

#[must_use]
fn card_node() -> Div {
    let (t, d) = (use_theme(), use_design());
    // `cn-card`: the edge is a ring (`ring-1`), drawn outside the box, so it takes no room.
    div()
        .named("card")
        .background(t.bind_ink(Tone::role(ColorRole::Card)))
        .provide_content(move || {
            let mut content = gui::style::ContentStyle::default().color(Some(t.color(ColorRole::CardForeground)));
            if let Some(role) = d.card().body {
                let text = t.text(role);
                content.text.size = Some(text.size);
                content.text.line_height = Some(LineHeight::Px(text.line_height));
            }
            content
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(move || d.density().card.gap)
        .radius(move || t.corner(d.card().corner))
        .ring(move || Ring::new(1.0, t.ink(d.elevation().card.ring)))
        .padding_y(move || d.density().card.padding)
        .shadow(move || t.shadow(d.elevation().card.shadow))
}

/// The header grid: title and description on the left, an optional
/// [`card_action`] in a column on the right.
#[must_use]
fn card_header() -> Div {
    let design = use_design();
    div()
        .named("card-header")
        .display(Display::Grid)
        .grid_auto_rows(Track::MinContent)
        .grid_columns(vec![Track::Fr(1.0), Track::Auto])
        .align_items(Align::Start)
        .gap(move || design.card().header_gap)
        .padding_x(move || design.density().card.padding)
}

#[must_use]
fn card_title(title: impl Into<String>) -> impl IntoElement {
    styled_title(text(title))
}

fn styled_title(title: gui::Text) -> gui::Text {
    let (theme, design) = (use_theme(), use_design());
    let role = move || theme.text(design.card().title);
    title
        .named("card-title")
        .text_size(move || role().size)
        .line_height(move || role().line_height)
        .font_weight(move || role().weight)
        .grid_column_start(1)
}

#[must_use]
fn card_description(description: impl Into<String>) -> impl IntoElement {
    let t = use_theme();
    text(description)
        .named("card-description")
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .text_size(14.0)
        .line_height(20.0)
        .grid_column_start(1)
}

/// Sits top-right in the header, beside title and description.
#[must_use]
fn card_action() -> Div {
    div()
        .named("card-action")
        .grid_column_start(2)
        .grid_row_span(2)
        .grid_row_start(1)
        .align_self(Align::Start)
        .justify_self(Align::End)
}

#[must_use]
fn card_content() -> Div {
    let design = use_design();
    div()
        .named("card-content")
        .padding_x(move || design.density().card.padding)
}

#[must_use]
fn card_footer() -> Div {
    let design = use_design();
    div()
        .named("card-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .padding_x(move || design.density().card.padding)
}

use crate::base_parts::{Content, Parts, build};

/// The scope for the card builder.
#[non_exhaustive]
pub struct CardScope;

/// The scope for the card header builder.
#[non_exhaustive]
pub struct CardHeaderScope;

#[must_use]
/// Builds the component from its parent-scoped parts.
///
/// ```compile_fail
/// shadcn::card(|card| card.header(|header| {
///     shadcn::kbd_group().child(header)
/// }));
/// ```
pub fn card(parts: impl for<'s> FnOnce(Parts<'s, CardScope>) -> Parts<'s, CardScope>) -> Div {
    build(card_node(), CardScope, parts)
}

/// Fills an existing behaviour container with sections of the enclosing card.
pub struct CardSection<'s>(crate::part::Brand<'s>);

/// A filled section ready for the card that supplied its scope.
pub type FilledCardSection<'s> = crate::part::ScopedPart<'s, CardScope>;

impl<'s> CardSection<'s> {
    /// Fills the supplied section container with children scoped to this card.
    pub fn fill(
        self,
        node: Div,
        parts: impl for<'p> FnOnce(Parts<'p, CardScope>) -> Parts<'p, CardScope>,
    ) -> FilledCardSection<'s> {
        FilledCardSection::new(build(node, CardScope, parts))
    }

    /// Fill the section's root, then install the behaviour that owns its visibility.
    pub fn wrap<E: IntoElement>(
        self,
        node: Div,
        parts: impl for<'p> FnOnce(Parts<'p, CardScope>) -> Parts<'p, CardScope>,
        wrap: impl FnOnce(Div) -> E,
    ) -> FilledCardSection<'s> {
        FilledCardSection::new(wrap(build(node, CardScope, parts)))
    }
}

impl Parts<'_, CardScope> {
    /// Appends a card section constructed in its own part scope.
    pub fn section(self, fill: impl for<'s> FnOnce(CardSection<'s>) -> FilledCardSection<'s>) -> Self {
        self.child(fill(CardSection(Default::default())).take())
    }

    /// Appends the header with scoped slots for its title, description and action.
    pub fn header(self, parts: impl for<'s> FnOnce(Parts<'s, CardHeaderScope>) -> Parts<'s, CardHeaderScope>) -> Self {
        let node = card_header();
        self.child(build(node, CardHeaderScope, parts))
    }
    /// Places body content inside the card’s padded content region.
    pub fn content(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = card_content();
        self.child(build(node, Content, parts))
    }
    /// Adds the footer content below the main body.
    pub fn footer(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = card_footer();
        self.child(build(node, Content, parts))
    }
}

impl Parts<'_, CardHeaderScope> {
    /// Applies card-title styling to the supplied text node.
    pub fn title_text(self, title: gui::Text) -> Self {
        self.child(styled_title(title))
    }

    /// Adds the title using the component’s heading treatment.
    pub fn title(self, value: impl Into<String>) -> Self {
        self.child(card_title(value))
    }
    /// Supplies secondary text describing the component.
    pub fn description(self, value: impl Into<String>) -> Self {
        self.child(card_description(value))
    }
    /// Places controls in the action slot of the card header.
    pub fn action(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = card_action();
        self.child(build(node, Content, parts))
    }
}
