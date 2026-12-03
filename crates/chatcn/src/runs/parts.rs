//! Pieces the Runs elements share: an off-screen polite announcer, the 28 px action button in its three tones (on
//! a plain surface or on ink), and a key-hint chip.

use gui::prelude::*;
use gui::{Color, Div, Live, Role, div, text};

use crate::motion;
use crate::theme::ChatcnHandle;

/// A polite live region out of sight, saying what `words` gives (nothing while it is empty).
pub(crate) fn announcer(name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    div()
        .named(name)
        .role(Role::Status)
        .aria_live(Live::Polite)
        .aria_label(move || Some(words()).filter(|w| !w.is_empty()))
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .pass_through()
}

/// How loud an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Text only, a fill on hover.
    Quiet,
    /// A hairline box.
    Outline,
    /// The filled primary: the one thing to do.
    Solid,
}

/// The colours of an action of `tone`: its text, its fill and its border.
fn colours(c: ChatcnHandle, tone: Tone, ink: bool, hovered: bool) -> (Color, Option<Color>, Option<Color>) {
    let t = c.get();
    // On ink the paper colour is the ink: `bg` is the text, `fg` the surface.
    let (paper, ink_c) = if ink { (t.fg, t.bg) } else { (t.bg, t.fg) };
    match tone {
        Tone::Quiet => {
            let text = if hovered { ink_c } else { ink_c.opacity(0.72) };
            (text, hovered.then(|| ink_c.opacity(0.1)), None)
        }
        Tone::Outline => (
            ink_c,
            Some(if hovered { ink_c.opacity(0.08) } else { paper }),
            Some(ink_c.opacity(0.2)),
        ),
        Tone::Solid => {
            let fill = if ink {
                t.bg
            } else if hovered {
                t.primary_hover
            } else {
                t.primary
            };
            (if ink { t.fg } else { t.primary_fg }, Some(fill), None)
        }
    }
}

/// A 28 px action named `name` in `tone`, on ink while `ink()`: add its glyph, its label and its click. It is a
/// button with press feedback and the focus ring; a label that hides keeps the button's name (`aria_label`).
pub(crate) fn act(c: ChatcnHandle, name: &'static str, tone: Tone, ink: impl Fn() -> bool + Clone + 'static) -> Div {
    let i = Interaction::new();
    let (ink2, ink3) = (ink.clone(), ink.clone());
    let el = div()
        .named(name)
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(6.0)
        .flex_shrink(0.0)
        .height(28.0)
        .padding_x(10.0)
        .radius(move || c.get().radius.sm)
        .text_size(13.0)
        .font_weight(500)
        .icon_size(14.0)
        .nowrap(true)
        .cursor(Cursor::Pointer)
        .text_color(move || colours(c, tone, ink(), i.hovered()).0)
        .background(move || colours(c, tone, ink2(), i.hovered()).1)
        .border(if tone == Tone::Outline { 1.0 } else { 0.0 })
        .border_color(move || colours(c, tone, ink3(), false).2.unwrap_or(gui::Color::TRANSPARENT))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    motion::pressable(el, i, motion::PRESS_SCALE)
}

/// A key cap: `A`, `Shift`, `↵`.
pub(crate) fn key_cap(c: ChatcnHandle, key: &str) -> Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .min_width(18.0)
        .height(18.0)
        .padding_x(4.0)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().inset)
        .text_size(11.0)
        .font_family(move || c.mono())
        .text_color(move || c.get().fg_muted)
        .child(text(key.to_owned()))
}
