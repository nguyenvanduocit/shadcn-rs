//! Marker (`ui/marker`): a quiet line in a thread (a branch switch, files
//! explored, "conversation compacted"), plain, between two rules, or above a
//! bottom border.

use gui::prelude::*;
use gui::{Div, div};

use crate::base_parts::{Content, Parts, build};
use crate::theme::{ColorRole, Tone, use_theme};

/// Selects the visual treatment applied to the marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MarkerVariant {
    /// Uses the preset’s standard marker treatment.
    #[default]
    Default,
    /// Centred between two rules.
    Separator,
    /// Above a bottom border.
    Border,
}

/// A marker with an optional glyph (pass `Element::Empty` for none) and a content builder. The separator's two rules are Vue's
/// `::before` and `::after`, so the marker lays out its parts itself.
#[must_use]
pub fn marker(
    variant: MarkerVariant,
    icon: impl IntoElement,
    content: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
) -> Div {
    let content = build(marker_content(variant), Content, content);
    let d = gui::row(|lay| {
        if variant == MarkerVariant::Separator {
            lay.fill(1.0, rule().margin_right(4.0));
        }
        if let Some(icon) = marker_icon(icon) {
            lay.hug(icon);
        }
        lay.fit(1.0, content);
        if variant == MarkerVariant::Separator {
            lay.fill(1.0, rule().margin_left(4.0));
        }
    });
    marker_box(d, variant)
}

/// A default marker with the icon centred above its words.
///
/// ```compile_fail
/// shadcn::marker_column(gui::Element::Empty, |content| shadcn::kbd().child(content));
/// ```
pub fn marker_column(
    icon: impl IntoElement,
    content: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>,
) -> Div {
    let content = build(marker_content(MarkerVariant::Default), Content, content);
    marker_box(
        gui::column(|lay| {
            if let Some(icon) = marker_icon(icon) {
                lay.hug(icon);
            }
            lay.hug(content);
        }),
        MarkerVariant::Default,
    )
}

fn marker_box(d: Div, variant: MarkerVariant) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let words = t.bind_text(move || design.text().metadata);
    let d = d
        .named("marker")
        .position(Position::Relative)
        .width(pct(100.0))
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(16.0)
        .provide_content(move || {
            let mut content = words();
            // Marker and trace use the same thread glyph size in every preset.
            content.icon_size = Some(design.trace().icon);
            content
        })
        .text_align(TextAlign::Left)
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)));
    match variant {
        MarkerVariant::Default | MarkerVariant::Separator => d,
        MarkerVariant::Border => d
            .border_bottom(1.0)
            .border_color(t.bind_ink(Tone::role(ColorRole::Border)))
            .padding_bottom(8.0),
    }
}

fn rule() -> Div {
    div()
        .height(1.0)
        .min_width(0.0)
        .flex(Flex::grow(1.0))
        .background(use_theme().bind_ink(Tone::role(ColorRole::Border)))
}

/// A marker the user can press (Vue renders it as a `<button>` or `<a>`):
/// it takes focus and brightens on hover; give it `.on_click`.
#[must_use]
pub fn marker_button(marker: Div) -> Div {
    let t = use_theme();
    marker
        .focusable()
        .cursor(Cursor::Pointer)
        .radius(8.0)
        .with_interaction(|mut d, i| {
            let ring = d.style_mut().ring;
            let shown = move || Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.5));
            d.text_color(move || {
                t.color(if i.hovered() {
                    ColorRole::Foreground
                } else {
                    ColorRole::MutedForeground
                })
            })
            .ring(move || if i.focus_visible() { Some(shown()) } else { ring })
        })
}

/// The slot for a thread marker's icon or spinner.
#[must_use]
fn marker_icon(child: impl IntoElement) -> Option<Div> {
    let child = child.into_element();
    if matches!(child, gui::Element::Empty) {
        return None;
    }
    let design = crate::use_design();
    Some(
        gui::row(|lay| {
            lay.hug(child);
        })
        .named("marker-icon")
        .align_items(Align::Start)
        .size(move || design.trace().icon)
        .flex_shrink(0.0),
    )
}

/// The marker's words; between rules they keep their width and centre.
#[must_use]
fn marker_content(variant: MarkerVariant) -> Div {
    let d = div().named("marker-content").min_width(0.0);
    match variant {
        MarkerVariant::Separator => d.flex(Flex::NONE).text_align(TextAlign::Center),
        MarkerVariant::Default | MarkerVariant::Border => d,
    }
}

/// A marker that is a link (Vue's `<a>` marker, `[a]:underline
/// [a]:underline-offset-3`): a [`marker_button`], underlined.
#[must_use]
pub fn marker_link(marker: Div) -> Div {
    marker_button(marker).underline(true).underline_offset(3.0)
}
