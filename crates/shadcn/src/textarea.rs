//! Textarea (`ui/textarea`): a multi-line text field that grows with its text.
//!
//! An [`Input`] that wraps its lines: it keeps its own text
//! (`default_value`) or the caller's (`model`, `v-model`), and Enter types a
//! newline.

use gui::prelude::*;
use gui::{Color, Properties, Style, Styled};

use crate::design::use_design;
use crate::input::Input;
use crate::theme::{ColorRole, use_theme};

/// A textarea (`<Textarea>`): empty, and keeping its own text, until told
/// otherwise. Style it as any node; its own classes come first.
#[must_use]
pub fn textarea() -> Input {
    let t = use_theme();
    let design = use_design();
    Input::new("textarea", Style::default())
        .multiline()
        .transition(Properties::COLOR | Properties::SHADOW)
        .text_color(move || t.color(ColorRole::Foreground))
        .border_color(move || t.color(ColorRole::Input))
        .display(Display::Flex)
        .min_height(64.0)
        .width(pct(100.0))
        .radius(8.0)
        .border(1.0)
        .background(move || {
            if t.colors().dark {
                t.color(ColorRole::Input).opacity(0.3)
            } else {
                Color::TRANSPARENT
            }
        })
        .padding_x(move || design.field().multiline_padding[0])
        .padding_y(move || design.field().multiline_padding[1])
        // `text-base md:text-sm`: a desktop window is taken to be past `md`.
        .text_size(14.0)
        .line_height(20.0)
        .shadow(
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.05)),
        )
}
