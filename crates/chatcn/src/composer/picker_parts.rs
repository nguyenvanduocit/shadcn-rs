//! Pieces the pickers and meters share: a polite announcer, text only a reader hears, and the quiet composer
//! trigger (a ghost button 28 or 32 px tall).

use gui::prelude::*;
use gui::{Div, Live, Role, div};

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

/// A chip entering: from 0.97 and transparent over 150 ms (the fade only under reduced motion).
pub(crate) fn chip_in() -> gui::Animation {
    let from = gui::motion::Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.scale(Some(0.97))
    };
    gui::Animation::new(vec![gui::motion::Keyframe::new(0.0, from)], 0.15, motion::EASE_OUT)
}

/// A chip leaving: to 0.96 and transparent over 140 ms.
pub(crate) fn chip_out() -> gui::Animation {
    let to = gui::motion::Pose::default().opacity(Some(0.0));
    let to = if motion::reduced() { to } else { to.scale(Some(0.96)) };
    gui::Animation::new(vec![gui::motion::Keyframe::new(1.0, to)], 0.14, motion::EASE_OUT)
}

/// A trigger's height, its paddings and its corner for a size (`small` is 28 px, else 32 px).
pub(crate) fn trigger_metrics(c: ChatcnHandle, small: bool) -> (f32, f32, f32, impl Fn() -> f32 + Clone + 'static) {
    let (h, start, end) = if small { (28.0, 8.0, 6.0) } else { (32.0, 10.0, 8.0) };
    (
        h,
        start,
        end,
        move || if small { c.get().radius.sm } else { c.get().radius.md },
    )
}

/// A quiet composer trigger: muted ink that darkens on hover or while `open`, the hover fill, 13 px medium text,
/// press feedback and the focus ring. `small` is 28 px tall, else 32 px. Add its name, children and handlers.
pub(crate) fn quiet_trigger(c: ChatcnHandle, small: bool, open: impl Fn() -> bool + Clone + 'static) -> Div {
    let i = Interaction::new();
    let (h, start, end, radius) = trigger_metrics(c, small);
    let lit = open.clone();
    let el = div()
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .min_width(0.0)
        .flex_shrink(1.0)
        .height(h)
        .padding_left(start)
        .padding_right(end)
        .radius(radius)
        .text_size(13.0)
        .font_weight(500)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            let t = c.get();
            if i.hovered() || lit() { t.fg } else { t.fg_muted }
        })
        .background(move || (i.hovered() || open()).then(|| c.get().fill_hover))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    motion::pressable(el, i, motion::PRESS_SCALE)
}
