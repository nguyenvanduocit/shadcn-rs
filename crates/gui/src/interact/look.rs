//! When a press shows (D534, ADR-0024): a mouse's at once and until it lets
//! go; a finger's or a pen's at once too, but in something that scrolls,
//! where it may be the start of a pan, once it has rested for
//! [`PRESS_SHOWS`] or lifted as a tap. A tap shows for [`PRESS_STAYS`] at
//! the least, so a quick one is seen; its click waits for neither. A pan, a
//! long press and a cancel end it at once.
//!
//! It shows in two flags: [`Interaction::pressed`] of the node pressed and
//! those above it, as `:active` has it, and [`Interaction::hovered`] of the
//! control pressed and what the finger is on in it ([`touch::lit`]), not of
//! what that control is in. So what a control looks like under a mouse is
//! what it looks like under a finger, with nothing of its own to say so.
//! Both are written in one place ([`InputState::write_pressed`]).
//!
//! [`Interaction::pressed`]: super::Interaction::pressed
//! [`Interaction::hovered`]: super::Interaction::hovered

use std::time::Duration;

use crate::geometry::Bounds;
use crate::gesture::{PRESS_SHOWS, PRESS_STAYS, SLOP};
use crate::layer::within;
use crate::layout::Frame;

use super::{Held, InputState, Pointer, touch};

/// When a pointer's press shows, in nanoseconds of the frame clock.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shows {
    /// It has shown since then.
    Since(u64),
    /// It shows from then on.
    From(u64),
}

impl Shows {
    /// It shows from `now` at the latest.
    pub(super) fn now(&mut self) {
        if matches!(self, Self::From(_)) {
            *self = Self::Since(crate::clock::current_nanos());
        }
    }
}

/// A tap that shows for a while after its finger lifted.
pub(super) struct Kept {
    pub(super) node: Held,
    until: u64,
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

impl InputState {
    /// The box node `i` has on screen.
    pub(super) fn box_on_screen(&self, frame: &Frame, i: usize) -> Bounds {
        let shown = self.shown(frame);
        shown.rect_on_screen(i, shown.bounds(i))
    }

    /// Where a press of `p` let go at `at` on screen lands: there, or, where
    /// the look of the press took what it went down on from under it (a
    /// button that goes down by a pixel, or gets smaller), the same place in
    /// that as it is now, so that its edge is clicked too. What moved
    /// further than a finger may ([`SLOP`]) went away, and is not.
    pub(super) fn carried(&self, frame: &Frame, p: &Pointer, at: (f32, f32)) -> (f32, f32) {
        let hit = p.hit.as_ref().and_then(|h| h.find(frame));
        let (Some(hit), Some(was)) = (hit, p.hit_box.filter(|b| b.contains(at.0, at.1))) else {
            return at;
        };
        // What came over it is on the point, not what it is in.
        let (under, ..) = self.locate(frame, at.0, at.1);
        if under.is_none_or(|u| u == hit || !within(frame, hit, u)) {
            return at;
        }
        let now = self.box_on_screen(frame, hit);
        let to = (
            now.x + (at.0 - was.x) / was.width * now.width,
            now.y + (at.1 - was.y) / was.height * now.height,
        );
        if (to.0 - at.0).hypot(to.1 - at.1) <= SLOP {
            to
        } else {
            at
        }
    }

    /// When the press of a contact that went down on node `h` shows.
    pub(super) fn shows(&self, frame: &Frame, h: Option<usize>) -> Shows {
        let now = crate::clock::current_nanos();
        let ways = [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)];
        if h.is_some_and(|h| ways.into_iter().any(|way| self.pan_scrolls(frame, h, way))) {
            crate::clock::after(PRESS_SHOWS, || {});
            Shows::From(now.saturating_add(nanos(PRESS_SHOWS)))
        } else {
            Shows::Since(now)
        }
    }

    /// Contact `p` lifted as a tap at `at`: the control it pressed shows for
    /// as long as a press does at the least, if the tap is still for it (it
    /// did not move away, nor something come over it).
    pub(super) fn keep_press(&mut self, frame: &Frame, p: &Pointer, at: (f32, f32)) {
        let now = crate::clock::current_nanos();
        let since = match p.shows {
            Shows::Since(at) => at,
            Shows::From(_) => now,
        };
        let until = since.saturating_add(nanos(PRESS_STAYS));
        let taps = |i: usize| match &p.aim {
            touch::Aim::Exact => {
                let at = self.carried(frame, p, at);
                let (under, ..) = self.locate(frame, at.0, at.1);
                let control = touch::lit(frame, i);
                under.zip(control).is_some_and(|(h, control)| within(frame, h, control))
            }
            touch::Aim::At(_) => self.tap_beside(frame, i, at).is_some(),
            touch::Aim::Gone => false,
        };
        let node = p.pressed(frame).filter(|&i| taps(i));
        if p.pressing
            && until > now
            && let Some(node) = node.and_then(|i| Held::of(frame, i))
        {
            self.kept.push(Kept { node, until });
            crate::clock::after(Duration::from_nanos(until.saturating_sub(now)), || {});
        }
    }

    /// The presses whose time has come show, and those whose time is up do
    /// not: whether there were any.
    pub(super) fn time_presses(&mut self, frame: &Frame) -> bool {
        let now = crate::clock::current_nanos();
        let mut due = false;
        for p in self.pointers.iter_mut().filter(|p| p.pressing) {
            if let Shows::From(at) = p.shows
                && at <= now
            {
                // Seen from this frame on, however late it is.
                p.shows = Shows::Since(now);
                due = true;
            }
        }
        due |= self.unkeep(|k| k.until <= now);
        if due {
            self.write_pressed(frame);
        }
        due
    }

    /// The taps `which` picks show no more: whether there were any.
    pub(super) fn unkeep(&mut self, which: impl Fn(&Kept) -> bool) -> bool {
        let kept = self.kept.len();
        self.kept.retain(|k| !which(k));
        self.kept.len() != kept
    }
}
