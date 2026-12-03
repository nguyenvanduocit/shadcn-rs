//! Textarea (`ui/textarea`): a multi-line text field that grows with its text.
//!
//! An [`Input`] that wraps its lines: it keeps its own text
//! (`default_value`) or the caller's (`model`, `v-model`), and Enter types a
//! newline.

use gui::prelude::*;
use gui::{Style, Styled};

use crate::design::use_design;
use crate::input::Input;
use crate::theme::{ColorRole, use_theme};

/// A textarea (`<Textarea>`): empty, and keeping its own text, until told
/// otherwise. Style it as any node; its own classes come first.
#[must_use]
pub fn textarea() -> Input {
    let t = use_theme();
    let design = use_design();
    let look = crate::input::FieldLook::new();
    look.surface(Input::new("textarea", Style::default()))
        .multiline()
        .text_color(move || t.color(ColorRole::Foreground))
        .radius(move || t.corner(design.corners().field_multiline))
        .display(Display::Flex)
        .min_height(64.0)
        .width(pct(100.0))
        .padding(move || look.padding(true))
        // `text-base md:text-sm`: a desktop window is taken to be past `md`.
        .text_size(move || t.text(design.text().field).size)
        .line_height(move || t.text(design.text().field).line_height)
}
