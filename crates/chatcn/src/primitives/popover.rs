//! chatcn's popover: shadcn's popover (trigger, anchor, focus, dismissal) on the chatcn surface with chatcn's motion.
//! Padding is 4 px, the right inset for a list; give text more (`.padding(12.0)`).

use gui::Div;
use gui::prelude::*;
use shadcn::{PopoverPanel, PopoverRoot};

use crate::motion;
use crate::primitives::{POPUP_INSET, popup_surface};

/// A popover opened by `trigger`; `build` fills its panel (`|p| p.align(SideAlign::Start).child(…)`). Everything
/// [`PopoverRoot`] offers (`open`, `default_open`, `on_open_change`, `modal`) applies.
pub fn popover(
    trigger: impl Into<Div>,
    build: impl for<'s> FnOnce(PopoverPanel<'s>) -> PopoverPanel<'s>,
) -> PopoverRoot {
    shadcn::popover(trigger, move |panel| build(look(panel)))
}

/// The chatcn look on a shadcn popover panel, before the caller's own styles.
fn look(panel: PopoverPanel<'_>) -> PopoverPanel<'_> {
    motion::popup(
        popup_surface(panel)
            .padding(POPUP_INSET)
            .width(Length::Auto)
            .min_width(180.0),
    )
}

/// A popover's title: the medium-weight line that names it.
#[must_use]
pub fn popover_title(text: impl Into<String>) -> gui::Text {
    gui::text(text.into()).font_weight(500).text_size(14.0)
}

/// A popover's description: secondary text under its title.
#[must_use]
pub fn popover_description(text: impl Into<String>) -> gui::Text {
    let c = crate::use_chatcn();
    gui::text(text.into())
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
}
