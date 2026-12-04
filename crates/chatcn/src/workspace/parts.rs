//! Pieces the Workspace elements share: a callback call, a polite announcer, the quiet icon button of a panel
//! header, and digit grouping.

use gui::prelude::*;
use gui::{Callback, Div, Live, Role, div};

use crate::motion;
use crate::theme::ChatcnHandle;

/// A picture as a view's key: pictures compare by identity (the same pixels), which is an equivalence, so a key
/// on it rebuilds the view for each new picture and for nothing else.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Picture(pub(crate) Option<gui::ImageSource>);

impl Eq for Picture {}

/// Call `f` with `v` when there is one.
pub(crate) fn call<T: 'static>(f: Option<&Callback<T>>, v: T) {
    if let Some(f) = f {
        let _ = f.call(v);
    }
}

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

/// A quiet square icon button `side` px wide: subtle ink that darkens on hover over the hover fill, press to 0.95,
/// the focus ring, its name from `label`, a 44 px hit area. Add `.on_click`, `.unavailable` and the glyph.
pub(crate) fn icon_button(c: ChatcnHandle, name: &'static str, side: f32, label: impl Fn() -> String + 'static) -> Div {
    let i = Interaction::new();
    let el = div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .size(side)
        .flex_shrink(0.0)
        .hit_slop((44.0 - side).max(0.0) / 2.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    motion::pressable(el, i, 0.95)
}

/// `n` with its thousands grouped: `12,480`.
pub(crate) fn group_digits(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len().saturating_sub(i)) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::group_digits;

    #[test]
    fn digits_group_by_thousands() {
        assert_eq!(group_digits(7), "7");
        assert_eq!(group_digits(1_000), "1,000");
        assert_eq!(group_digits(12_480_001), "12,480,001");
    }
}
