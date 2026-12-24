//! What a finger on a control means until it lifts, as `UIControl` and
//! `UIScrollView` share it: it presses the control while it is on it or
//! near it, unless something under it scrolls or drags the way it goes; and
//! a finger held into a menu slides over its items.

use crate::compositor::{main_way, motion, wheel_takes};
use crate::events::PointerEvent;
use crate::layout::Frame;

use super::shown::laid_scroll;
use super::{Held, InputState, Outcome, Pointer, Reach};

/// How far outside a control a finger still presses it, in logical pixels:
/// Flutter's figure for iOS.
const NEAR: f32 = 70.0;

/// The nearest node from `h` up that a tap clicks.
pub(super) fn control(frame: &Frame, h: usize) -> Option<usize> {
    Reach::Activation.target(frame, h, |b| b.handlers.click.is_some())
}

impl InputState {
    /// Whether contact `p`, down on a control, still presses it with its
    /// finger at `at` on screen: near it, and on no other control (a finger
    /// that slid from one option onto the next means neither).
    pub(super) fn presses(&self, frame: &Frame, p: &Pointer, at: (f32, f32)) -> bool {
        let Some(i) = p
            .hit
            .as_ref()
            .and_then(|h| h.find(frame))
            .and_then(|h| control(frame, h))
        else {
            return false;
        };
        let (under, ..) = self.locate(frame, at.0, at.1);
        if let Some(other) = under.and_then(|h| control(frame, h))
            && !frame.ancestors(i).any(|a| a == other)
        {
            return false;
        }
        let shown = self.shown(frame);
        let b = shown.rect_on_screen(i, shown.bounds(i));
        at.0 >= b.x - NEAR && at.0 <= b.right() + NEAR && at.1 >= b.y - NEAR && at.1 <= b.bottom() + NEAR
    }

    /// Whether a finger that moves the content by `pan` from node `h`
    /// scrolls something: a node that takes wheels, or a container that
    /// scrolls the way it mostly goes, moved or held against its edge.
    pub(super) fn pan_scrolls(&self, frame: &Frame, h: usize, pan: (f32, f32)) -> bool {
        let way = main_way(motion::units2(pan));
        frame.ancestors(h).filter(|&i| self.reaches_scroll(frame, i)).any(|i| {
            frame
                .behaviour(i)
                .is_some_and(|b| Reach::Gesture.runs_on(b) && b.handlers.wheel.is_some())
                || frame
                    .node(i)
                    .and_then(laid_scroll)
                    .is_some_and(|s| wheel_takes(s.user_range(), way))
        })
    }

    /// A contact held into a long press moved to `at` on screen: what is
    /// under it is told as a mouse's moves are, so a menu's items light up
    /// as the finger slides over them, with a tick at each.
    pub(super) fn slide(&mut self, frame: &Frame, k: usize, at: (f32, f32)) -> Outcome {
        let (h, ..) = self.locate(frame, at.0, at.1);
        let item = h.and_then(|h| Reach::Activation.target(frame, h, |b| b.handlers.release.is_some()));
        let Some(p) = self.pointers.get_mut(k) else {
            return Outcome::default();
        };
        let was = p.over.as_ref().and_then(|o| o.find(frame));
        if item != was {
            p.over = item.and_then(|i| Held::of(frame, i));
            if item.is_some() {
                crate::haptic::selection();
            }
        }
        let Some(h) = h else { return Outcome::redraw() };
        let shown = self.shown(frame);
        for i in frame.ancestors(h) {
            if let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.pointer.clone()) {
                let ((x, y), bounds) = shown.event(i, at);
                f(&PointerEvent {
                    x,
                    y,
                    window_position: at,
                    bounds,
                });
            }
        }
        Outcome::redraw()
    }
}
