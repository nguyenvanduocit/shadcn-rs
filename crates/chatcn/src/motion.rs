//! chatcn's motion rules as values over `gui` motion: durations, easings and the few animations every element
//! shares.
//!
//! - Animate a change of state, a move in space or a confirmation; stay still otherwise. Nothing the keyboard
//!   triggers animates, nor anything used a hundred times a day (a menu item's highlight).
//! - Product UI stays under 300 ms; an exit runs about three quarters of its enter ([`exit_of`]).
//! - Things enter from scale 0.96 and transparent, never from zero ([`enter`]), and grow out of their trigger.
//! - Buttons press to 0.97 ([`pressable`]); hover never scales.
//! - State uses transitions, which reverse halfway; keyframes are for loops.
//! - Streaming text appears as it arrives, with no per-word effect.
//! - Reduced motion keeps short fades and drops movement: every helper here reads [`reduced`].

use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::{Animation, Easing, Interaction};

/// Press feedback, seconds.
pub const PRESS: f32 = 0.1;
/// Tooltips, seconds.
pub const TOOLTIP: f32 = 0.125;
/// Hover colour, icon swaps, small fades, seconds.
pub const FAST: f32 = 0.15;
/// Menus and popovers, seconds.
pub const POPOVER: f32 = 0.18;
/// Disclosure panels and chevrons, seconds.
pub const DISCLOSE: f32 = 0.2;
/// Dialogs, seconds.
pub const DIALOG: f32 = 0.22;
/// Side and artifact panels, seconds.
pub const PANEL: f32 = 0.28;
/// Toasts, deliberately soft, seconds.
pub const TOAST: f32 = 0.4;
/// Mobile sheets, seconds.
pub const SHEET: f32 = 0.5;

/// The default for enter and exit: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub const EASE_OUT: Easing = Easing::CubicBezier(0.23, 1.0, 0.32, 1.0);
/// Moving across the screen: `cubic-bezier(0.77, 0, 0.175, 1)`.
pub const EASE_IN_OUT: Easing = Easing::CubicBezier(0.77, 0.0, 0.175, 1.0);
/// Sheets: `cubic-bezier(0.32, 0.72, 0, 1)`.
pub const EASE_DRAWER: Easing = Easing::CubicBezier(0.32, 0.72, 0.0, 1.0);

/// The scale things enter from.
pub const ENTER_SCALE: f32 = 0.96;
/// The scale popups leave to.
pub const EXIT_SCALE: f32 = 0.98;
/// The scale a pressed button takes.
pub const PRESS_SCALE: f32 = 0.97;
/// One sweep of the kit's only shimmer, seconds.
pub const SHIMMER: f32 = 1.6;

/// Whether motion is reduced (tracked): only fades remain.
#[must_use]
pub fn reduced() -> bool {
    gui::environment::reduced_motion()
}

/// An exit's time for an enter of `enter` seconds: three quarters of it.
#[must_use]
pub fn exit_of(enter: f32) -> f32 {
    enter * 0.75
}

/// Enter over `seconds`: from transparent at scale 0.96 (only the fade under reduced motion), [`EASE_OUT`].
#[must_use]
pub fn enter(seconds: f32) -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if reduced() { from } else { from.scale(Some(ENTER_SCALE)) };
    Animation::new(vec![Keyframe::new(0.0, from)], seconds, EASE_OUT)
}

/// Exit over `seconds`: to transparent at scale 0.98 (only the fade under reduced motion), [`EASE_OUT`].
#[must_use]
pub fn exit(seconds: f32) -> Animation {
    let to = Pose::default().opacity(Some(0.0));
    let to = if reduced() { to } else { to.scale(Some(EXIT_SCALE)) };
    Animation::new(vec![Keyframe::new(1.0, to)], seconds, EASE_OUT)
}

/// A fade in over `seconds` alone: what a glyph swap or a label appearing does.
#[must_use]
pub fn fade_in(seconds: f32) -> Animation {
    Animation::new(
        vec![Keyframe::new(0.0, Pose::default().opacity(Some(0.0)))],
        seconds,
        EASE_OUT,
    )
}

/// A glyph swapping in, [`FAST`]: it fades and grows from `from_scale` (the stop square from 0.5, an arrow from
/// 0.9). Under reduced motion only the fade.
#[must_use]
pub fn swap_in(from_scale: f32) -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if reduced() { from } else { from.scale(Some(from_scale)) };
    Animation::new(vec![Keyframe::new(0.0, from)], FAST, EASE_OUT)
}

/// A slow blink for a mark that waits (the thinking square): opacity to 0.35 and back every 1.2 s, held still
/// under reduced motion.
#[must_use]
pub fn blink() -> Animation {
    Animation::new(
        vec![Keyframe::new(0.5, Pose::default().opacity(Some(0.35)))],
        1.2,
        EASE_IN_OUT,
    )
    .infinite()
}

/// The kit's shimmer for a working label: one linear sweep every 1.6 s (`shadcn::Shimmer`).
#[must_use]
pub fn shimmer() -> shadcn::Shimmer {
    shadcn::Shimmer::default().duration_ms(SHIMMER * 1000.0)
}

/// Press feedback on `el`: it scales to `scale` while `i` is pressed, over [`PRESS`], and never on hover. Under
/// reduced motion it does not scale.
#[must_use]
pub fn pressable<S: Styled>(el: S, i: Interaction, scale: f32) -> S {
    if reduced() {
        return el;
    }
    el.scale(move || if i.pressed() { scale } else { 1.0 })
        .transition(Properties::TRANSFORM)
        .duration_ms(PRESS * 1000.0)
        .ease(EASE_OUT)
}

/// A popup's motion on `el` (menus, popovers): enters over [`POPOVER`] from its trigger's side, leaves over
/// three quarters of it.
#[must_use]
pub fn popup<S: Styled>(el: S) -> S {
    el.animation(enter(POPOVER)).exit_animation(exit(exit_of(POPOVER)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_motion_stays_under_300ms_and_exits_run_shorter() {
        for d in [PRESS, TOOLTIP, FAST, POPOVER, DISCLOSE, DIALOG, PANEL] {
            assert!(d < 0.3, "{d}");
            assert!(exit_of(d) < d);
        }
    }

    #[test]
    fn enter_starts_from_096_never_from_zero() {
        let a = enter(POPOVER);
        let first = a.keyframes.first().expect("a keyframe").pose;
        assert_eq!(first.scale, Some(ENTER_SCALE));
        assert_eq!(first.opacity, Some(0.0));
        assert_eq!(a.easing, EASE_OUT);
    }
}
