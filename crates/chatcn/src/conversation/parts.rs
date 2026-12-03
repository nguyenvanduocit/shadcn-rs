//! Pieces several Conversation elements share: the quiet icon button of the message toolbar and the navigator, a
//! callback call, and a polite announcer.

use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::{Animation, Callback, Div, Icon, Live, Role, div, icon};

use crate::motion;
use crate::theme::ChatcnHandle;

/// Call `f` with `v` when there is one.
pub(crate) fn call<T: 'static>(f: Option<&Callback<T>>, v: T) {
    if let Some(f) = f {
        let _ = f.call(v);
    }
}

/// A quiet square icon button `side` px wide (24 or 28): subtle ink that darkens on hover over the hover fill,
/// press to 0.95, the focus ring, its name from `label`, a 44 px hit area. Add `.on_click`, `.unavailable` and
/// what else it needs.
pub(crate) fn icon_button(
    c: ChatcnHandle,
    name: &'static str,
    side: f32,
    label: impl Fn() -> String + 'static,
    glyph: Div,
) -> Div {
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
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(glyph);
    motion::pressable(el, i, 0.95)
}

/// Fade in rising `px` over `seconds` (only the fade under reduced motion), the kit's ease out.
pub(crate) fn rise(px: f32, seconds: f32) -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::Calc::px(px)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], seconds, motion::EASE_OUT)
}

/// A glyph box holding `g`, the size its button sets.
pub(crate) fn glyph(g: Icon) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(icon(g))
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
