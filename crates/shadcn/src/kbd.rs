//! Kbd (`ui/kbd`): a keyboard key, and a group of keys.

use gui::prelude::*;
use gui::{Div, div};

use crate::theme::{ColorRole, Tone, use_theme};

/// One key; put its label (text, or an icon at `.size(12.0)` as shadcn's
/// `[&_svg]:size-3`) in with `.child`.
#[must_use]
pub fn kbd() -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let role = move || {
        t.text(crate::design::TextRole {
            size: design.kbd().text,
            ..crate::design::TextRole::step(crate::theme::TextStep::Xs, 500)
        })
    };
    div()
        .named("kbd")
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
        .font_family(move || role().family)
        .text_size(move || role().size)
        .line_height(move || role().line_height)
        .font_weight(500)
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
    kbd()
        .background(move || {
            t.color(ColorRole::Background)
                .opacity(if t.colors().dark { 0.1 } else { 0.2 })
        })
        .text_color(t.bind_ink(Tone::role(ColorRole::Background)))
}
