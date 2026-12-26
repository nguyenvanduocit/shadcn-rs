//! What a finger on a control means until it lifts, as `UIControl` and
//! `UIScrollView` share it: it presses the control while it is on it or
//! near it, unless something under it scrolls or drags the way it goes; and
//! a finger held into a menu slides over its items.
//!
//! **A small control is easy to hit** (D533, ADR-0024). A finger that goes
//! down on no control, or on one that holds others (a row with an action),
//! presses the control nearest to it of those it is at most half of what
//! they are short of [`TARGET`] from, side by side. A control reaches as far
//! as the one it is in, not out of it. It is settled as the finger goes
//! down, as Chrome's touch adjustment does it, and the tap goes to a point
//! in that control ([`Around::middle`]), so its focus, its caret, its click
//! and what a second tap does (a word selected) are those of a tap there.
//! Only the tap and the pressed look go to it: a long press, a selection, a
//! pan and a drag stay where the finger is.

use crate::compositor::{main_way, motion, wheel_takes};
use crate::events::PointerEvent;
use crate::gesture::TARGET;
use crate::layer::within;
use crate::layout::{Behaviour, Frame};

use super::shown::{Around, laid_scroll};
use super::{Held, InputState, Outcome, Pointer, Reach, is_control};

/// What a finger that went down beside a control presses.
#[derive(Clone)]
pub(super) enum Aim {
    /// What it is on.
    Exact,
    /// This control beside it.
    At(Held),
    /// Nothing: that control has gone since. What the finger is on does not
    /// take its place.
    Gone,
}

/// Whether a tap on the node `b` describes does something there.
fn takes_tap(b: &Behaviour) -> bool {
    let h = &b.handlers;
    h.click.is_some()
        || h.mouse_down.is_some()
        || h.press_focuses.is_some()
        || h.label_for.is_some()
        || b.field.is_some()
}

/// Whether a finger on the node `b` describes is for that node, so that only
/// a control inside it may take its tap: it takes taps, drags or raw
/// touches, or says it is a control.
fn keeps_finger(b: &Behaviour) -> bool {
    takes_tap(b) || b.handlers.drag.is_some() || b.handlers.touch.is_some() || is_control(b)
}

/// The nearest node from `h` up that `is` picks.
fn nearest(frame: &Frame, h: usize, is: fn(&Behaviour) -> bool) -> Option<usize> {
    frame.ancestors(h).find(|&i| frame.behaviour(i).is_some_and(is))
}

/// The control a finger pressing node `h` lights up: the nearest from it up.
/// Not what that is in, a row whose action is pressed; and plain content
/// lights nothing.
pub(super) fn lit(frame: &Frame, h: usize) -> Option<usize> {
    nearest(frame, h, |b| takes_tap(b) || is_control(b))
}

/// Whether a finger that pressed node `h` and drags node `d` drags what it
/// pressed: a control that moves with it, not one that takes a tap inside
/// what is dragged (a button in a drawer), which the drag took the press
/// from.
pub(super) fn drags_control(frame: &Frame, h: usize, d: usize) -> bool {
    lit(frame, h).is_some_and(|c| within(frame, c, d) && !frame.behaviour(c).is_some_and(takes_tap))
}

/// How far outside a control a finger still presses it, in logical pixels:
/// Flutter's figure for iOS.
const NEAR: f32 = 70.0;

/// The nearest node from `h` up that a tap clicks.
pub(super) fn control(frame: &Frame, h: usize) -> Option<usize> {
    Reach::Activation.target(frame, h, |b| b.handlers.click.is_some())
}

impl InputState {
    /// The control beside a finger that went down at `at` on screen, on node
    /// `h`, which its tap is for in place of `h`; `None` when it is for what
    /// is there. In the layers `h` is in, and next in what keeps the finger
    /// there; of several the nearest, and as near the one painted last. A
    /// disabled one keeps its place: its tap does nothing, and is no other's.
    pub(super) fn beside(&self, frame: &Frame, h: usize, at: (f32, f32)) -> Option<usize> {
        let owner = nearest(frame, h, keeps_finger);
        if owner.is_some_and(|o| {
            !Reach::Activation.reaches(frame, h, o) || !frame.behaviour(o).is_some_and(Behaviour::takes_clicks)
        }) {
            return None;
        }
        let mut best: Option<(f32, usize)> = None;
        for a in self.shown(frame).around(at, TARGET) {
            let i = a.node;
            // A span of a text is as long as its words: a finger is on it or
            // not.
            let small = frame.node(i).is_some_and(|n| n.span.is_none()) && frame.behaviour(i).is_some_and(takes_tap);
            let keeper = || {
                frame
                    .ancestors(i)
                    .skip(1)
                    .find(|&k| frame.behaviour(k).is_some_and(keeps_finger))
            };
            if !small || a.takes || keeper() != owner || !self.same_layers(frame, h, i) {
                continue;
            }
            if let Some(i) = self.taps(frame, &a)
                && best.is_none_or(|(least, _)| a.far <= least)
            {
                best = Some((a.far, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// Where a finger that went down at `at` on screen beside control `i`
    /// taps it, as it is shown now; `None` when it is out of its reach, or
    /// a layer came over the finger since.
    pub(super) fn tap_beside(&self, frame: &Frame, i: usize, at: (f32, f32)) -> Option<(f32, f32)> {
        let (h, ..) = self.locate(frame, at.0, at.1);
        if !self.same_layers(frame, h?, i) {
            return None;
        }
        let around = self.shown(frame).around(at, TARGET);
        around
            .iter()
            .find(|a| within(frame, i, a.node) && self.taps(frame, a) == Some(i))
            .map(|a| a.middle)
    }

    /// The control a tap in the middle of the control `a` is for: `a`, or
    /// one shown in it. `None` when something else lies over it there.
    fn taps(&self, frame: &Frame, a: &Around) -> Option<usize> {
        let (there, ..) = self.locate(frame, a.middle.0, a.middle.1);
        let i = nearest(frame, there?, takes_tap)?;
        (within(frame, i, a.node) && (i == a.node || self.shown(frame).drawn(i))).then_some(i)
    }

    /// Whether nodes `a` and `b` are inside the same layers: a tap outside
    /// one is no tap in it.
    fn same_layers(&self, frame: &Frame, a: usize, b: usize) -> bool {
        let layer = |i: usize| frame.node(i).map(|n| frame.layer_number(n));
        let entries = &self.layers.entries;
        layer(a) == layer(b)
            && entries
                .iter()
                .all(|e| within(frame, a, e.node) == within(frame, b, e.node))
    }

    /// Whether contact `p`, down on a control, still presses it with its
    /// finger at `at` on screen: near it, and on no other control (a finger
    /// that slid from one option onto the next means neither).
    pub(super) fn presses(&self, frame: &Frame, p: &Pointer, at: (f32, f32)) -> bool {
        let Some(i) = p.pressed(frame).and_then(|h| control(frame, h)) else {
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
