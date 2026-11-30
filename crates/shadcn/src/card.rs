//! Card (`ui/card`): a bordered surface with header, title, description,
//! action, content and footer slots.

use gui::prelude::*;
use gui::{Div, IntoElement, Track, div, text};

use crate::design::use_design;
use crate::theme::{theme, use_theme};

#[must_use]
pub fn card() -> Div {
    let t = theme();
    let (th, d) = (use_theme(), use_design());
    let (level, pad) = (d.elevation().card, d.density().card);
    // `cn-card`: the edge is a ring (`ring-1`), drawn outside the box, so it takes no room.
    div()
        .named("card")
        .background(t.card)
        .text_color(t.card_foreground)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(pad.gap)
        .radius(th.corner(d.card().corner))
        .ring(Ring::new(1.0, th.ink(level.ring)))
        .padding_y(pad.padding)
        .shadow(th.shadow(level.shadow))
        .when_some(d.card().body, |c, role| {
            let text = th.text(role);
            c.text_size(text.size).line_height(text.line_height)
        })
}

/// The header grid: title and description on the left, an optional
/// [`card_action`] in a column on the right.
#[must_use]
pub fn card_header() -> Div {
    div()
        .named("card-header")
        .display(Display::Grid)
        .grid_auto_rows(Track::MinContent)
        .grid_columns(vec![Track::Fr(1.0), Track::Auto])
        .align_items(Align::Start)
        .gap(use_design().card().header_gap)
        .padding_x(use_design().density().card.padding)
}

#[must_use]
pub fn card_title(title: impl Into<String>) -> impl IntoElement {
    let role = use_theme().text(use_design().card().title);
    text(title)
        .named("card-title")
        .text_size(role.size)
        .line_height(role.line_height)
        .font_weight(role.weight)
        .grid_column_start(1)
}

#[must_use]
pub fn card_description(description: impl Into<String>) -> impl IntoElement {
    let t = theme();
    text(description)
        .named("card-description")
        .text_color(t.muted_foreground)
        .text_size(14.0)
        .line_height(20.0)
        .grid_column_start(1)
}

/// Sits top-right in the header, beside title and description.
#[must_use]
pub fn card_action() -> Div {
    div()
        .named("card-action")
        .grid_column_start(2)
        .grid_row_span(2)
        .grid_row_start(1)
        .align_self(Align::Start)
        .justify_self(Align::End)
}

#[must_use]
pub fn card_content() -> Div {
    div()
        .named("card-content")
        .padding_x(use_design().density().card.padding)
}

#[must_use]
pub fn card_footer() -> Div {
    div()
        .named("card-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .padding_x(use_design().density().card.padding)
}
