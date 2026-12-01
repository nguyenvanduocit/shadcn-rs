//! Badge (`ui/badge`): a small label in four variants.

use gui::prelude::*;
use gui::{Color, Div, Properties, div};

use crate::design::{BadgeKind, use_design};
use crate::theme::{ColorRole, use_theme};

/// Selects the badge colours for the active design’s boxed or text treatment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BadgeVariant {
    /// Uses primary colours, with primary foreground on a boxed badge.
    #[default]
    Default,
    /// Uses secondary colours when boxed and foreground text otherwise.
    Secondary,
    /// Uses destructive text with a scheme-dependent tint when boxed.
    Destructive,
    /// Uses foreground text and adds a border to boxed badges.
    Outline,
}

/// A badge box; add its text and a `size-3` icon with `.child`.
#[must_use]
pub fn badge(variant: BadgeVariant) -> Div {
    let t = use_theme();
    let design = use_design();
    let boxed = move || design.badge().kind == BadgeKind::Box;
    let role = move || t.text(design.badge().text);
    let d = div()
        .named("badge")
        .transition(Properties::COLOR | Properties::SHADOW)
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || t.corner(design.badge().corner))
        .border(move || if boxed() { 1.0 } else { 0.0 })
        .height(move || {
            if boxed() {
                px(design.badge().height)
            } else {
                Length::Auto
            }
        })
        .padding_x(move || if boxed() { design.badge().padding_x } else { 0.0 })
        .text_size(move || role().size)
        .line_height(move || role().line_height)
        .font_weight(move || role().weight)
        .nowrap(true)
        .flex_shrink(0.0)
        .icon_size(12.0)
        .gap(4.0)
        .overflow(Overflow::Hidden);
    d.border_color(move || {
        if boxed() && variant == BadgeVariant::Outline {
            t.color(ColorRole::Border)
        } else {
            Color::TRANSPARENT
        }
    })
    .background(move || {
        if !boxed() {
            return None;
        }
        match variant {
            BadgeVariant::Default => Some(t.color(ColorRole::Primary)),
            BadgeVariant::Secondary => Some(t.color(ColorRole::Secondary)),
            // `cn-badge-variant-destructive`: `bg-destructive/10 text-destructive
            // dark:bg-destructive/20` (style-vega.css:107-109).
            BadgeVariant::Destructive => Some(
                t.color(ColorRole::Destructive)
                    .opacity(if t.scheme() == crate::Scheme::Dark { 0.2 } else { 0.1 }),
            ),
            BadgeVariant::Outline => None,
        }
    })
    .text_color(move || match (variant, boxed()) {
        (BadgeVariant::Default, true) => t.color(ColorRole::PrimaryForeground),
        (BadgeVariant::Secondary, true) => t.color(ColorRole::SecondaryForeground),
        (BadgeVariant::Destructive, _) => t.color(ColorRole::Destructive),
        (BadgeVariant::Default, false) => t.color(ColorRole::Primary),
        (BadgeVariant::Secondary, false) | (BadgeVariant::Outline, _) => t.color(ColorRole::Foreground),
    })
}
