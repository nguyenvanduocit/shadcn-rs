//! What the review and safety elements share: a key hint on a button and the colour of a data tone.

use gui::prelude::*;
use gui::{Color, Div, div, text};

use crate::data::DataTone;
use crate::data::parts::tone_color;
use crate::theme::ChatcnHandle;

/// The key that does a button's action, drawn on it; hidden, as the button's name already says it.
pub(crate) fn kbd_hint(c: ChatcnHandle, key: char) -> Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .min_width(18.0)
        .height(18.0)
        .padding_x(4.0)
        .margin_left(2.0)
        .radius(move || c.get().radius.sm)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg_subtle)
        .child(
            text(key.to_string())
                .text_size(10.5)
                .font_weight(500)
                .font_family(move || c.mono())
                .text_color(move || c.get().fg_muted),
        )
}

/// The colour of `tone` in the current theme.
pub(crate) fn tone_of(c: ChatcnHandle, tone: DataTone) -> Color {
    tone_color(&c.get(), tone)
}
