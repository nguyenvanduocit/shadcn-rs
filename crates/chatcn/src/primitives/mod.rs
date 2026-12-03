//! chatcn's floating parts over shadcn's: [`menu`] (shadcn's dropdown menu), [`popover`] and [`dialog`]. Their
//! behaviour (focus, dismissal, keyboard, roles) is shadcn's and the engine's; these give them chatcn's surface
//! (the card colour, a hairline, the kit's shadow and radii, kept concentric with the rows inside) and chatcn's
//! motion (in from 0.96 over 180 ms, out to 0.98 over three quarters of that).
//!
//! [`popup_surface`] is exported so other floating parts match them exactly; [`crate::motion::popup`] is their
//! motion.
//!
//! The crate `primitives` (behaviour without look) is `::primitives` inside this crate.

pub mod dialog;
pub mod menu;
pub mod popover;

use gui::prelude::*;
use shadcn::theme::ShadowStep;

use crate::theme::use_chatcn;

/// The padding inside a popup that holds rows: 4 px, so a row's corner is the popup's less 4.
pub const POPUP_INSET: f32 = 4.0;

/// chatcn's popup surface on `el`: the card colour, a hairline in the border colour, the `lg` radius and a
/// raised shadow, following the theme.
#[must_use]
pub fn popup_surface<S: Styled>(el: S) -> S {
    let c = use_chatcn();
    let theme = c.shadcn();
    el.background(move || c.get().card)
        .text_color(move || c.get().fg)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .shadow(move || theme.shadow(ShadowStep::Lg))
}
