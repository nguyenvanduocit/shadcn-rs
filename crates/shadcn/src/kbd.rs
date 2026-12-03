//! Kbd (`ui/kbd`): a keyboard key, and a group of keys.

use gui::prelude::*;
use gui::{Div, div};

use crate::theme::{ColorRole, Tone, use_theme};

/// One key. An unsized child icon uses the keycap's 12 px glyph size.
#[must_use]
pub fn kbd() -> Div {
    let t = use_theme();
    let design = crate::use_design();
    div()
        .provide_content(t.bind_text(move || crate::design::TextRole {
            size: design.kbd().text,
            ..crate::design::TextRole::step(crate::theme::TextStep::Xs, 500)
        }))
        .named("kbd")
        .icon_size(12.0)
        .background(t.bind_ink(Tone::role(ColorRole::Muted)))
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .pass_through()
        .display(Display::Flex)
        .inline(true)
        .height(move || design.kbd().height)
        .min_width(move || design.kbd().height)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(4.0)
        .radius(move || t.corner(design.kbd().corner))
        .padding_x(move || design.kbd().padding_x)
}

/// Keys pressed together.
#[must_use]
pub fn kbd_group() -> Div {
    div()
        .named("kbd-group")
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .gap(4.0)
}

/// A key inside a tooltip, inverted with it
/// (`[[data-slot=tooltip-content]_&]:bg-background/20 text-background`,
/// `/10` in dark).
#[must_use]
pub fn kbd_on_tooltip() -> Div {
    let t = use_theme();
    let design = crate::use_design();
    kbd()
        .radius(move || t.corner(design.kbd().tooltip_corner))
        .background(move || {
            t.color(ColorRole::Background)
                .opacity(if t.colors().dark { 0.1 } else { 0.2 })
        })
        .text_color(t.bind_ink(Tone::role(ColorRole::Background)))
}
