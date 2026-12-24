//! A container a finger scrolled goes on after it lifts, slowing as a
//! phone's own does (`UIScrollView`'s deceleration), and stops where a
//! finger touches it. A trackpad's is the platform's or the compositor's
//! ([`crate::compositor`]); a finger's pan scrolls on the UI thread, and so
//! does this.

use std::time::Duration;

use crate::compositor::{Fling, motion};
use crate::layout::Frame;

use super::shown::laid_scroll;
use super::{Held, Holder, InputState, Pointer};

/// How far back from its lift a finger's speed is measured: Flutter's
/// `VelocityTracker` horizon. The lift's own time counts, so a finger that
/// rested before it lifted glides slower, and not at all past it.
const WINDOW: Duration = Duration::from_millis(100);

/// The fastest a glide starts, pixels a second (Flutter's
/// `kMaxFlingVelocity`): moves the system told late, all at once, are no
/// such speed.
const FASTEST: f32 = 8000.0;

/// Slower than this a glide is as good as at rest: a finger that touches it
/// may tap.
const CRAWL: f32 = 50.0;

/// How soon after a frame the next is asked for: within one of a 120 Hz
/// display, whichever the display's is.
const TICK: Duration = Duration::from_millis(8);

/// What a contact's pan moved lately: when, and by how much, in the way an
/// offset grows.
#[derive(Default)]
pub(super) struct Pulled(Vec<(u64, (f32, f32))>);

impl Pulled {
    pub(super) fn record(&mut self, at: u64, by: (f32, f32)) {
        let window = nanos(WINDOW);
        self.0.retain(|(t, _)| at.saturating_sub(*t) <= window);
        self.0.push((at, by));
    }

    /// Its speed at `lift`, pixels a second: what it moved after its first
    /// step within [`WINDOW`], over the time from that step.
    fn speed(&self, lift: u64) -> (f32, f32) {
        let window = nanos(WINDOW);
        let mut steps = self.0.iter().filter(|(t, _)| lift.saturating_sub(*t) <= window);
        let Some((first, _)) = steps.next() else {
            return (0.0, 0.0);
        };
        let seconds = Duration::from_nanos(lift.saturating_sub(*first)).as_secs_f32();
        if seconds <= 0.0 {
            return (0.0, 0.0);
        }
        let (x, y) = steps.fold((0.0_f32, 0.0_f32), |a, (_, d)| (a.0 + d.0, a.1 + d.1));
        let one = |d: f32| (d / seconds).clamp(-FASTEST, FASTEST);
        (one(x), one(y))
    }
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// A container gliding on after the finger that scrolled it lifted.
pub(super) struct Glide {
    node: Held,
    fling: Fling,
    /// How much of the fling it was moved by.
    applied: motion::Exact,
    /// Its holder's count of jumps ([`Holder::generation`]): one the app
    /// makes since ends the glide.
    generation: u64,
    timer: crate::clock::TimerId,
}

impl InputState {
    /// Contact `p`, which scrolled, lifted: what it scrolled glides on.
    pub(super) fn glide_from(&mut self, frame: &Frame, p: &Pointer) {
        let Some((_, Some(held))) = p.latch.holds() else {
            return;
        };
        let Some(i) = held.find(frame) else { return };
        let (Some(scroll), Some(holder), Some(node)) = (
            frame.node(i).and_then(laid_scroll),
            Holder::of(frame, i),
            Held::of(frame, i),
        ) else {
            return;
        };
        let now = crate::clock::current_nanos();
        // Along the axes it scrolls, as its offset grows.
        let (x, y) = p.pulled.speed(now);
        let rtl = frame
            .node(i)
            .is_some_and(|n| n.look.text.direction == crate::style::Direction::Rtl);
        let range = scroll.user_range();
        let x = if range.end.0 <= range.start.0 {
            0.0
        } else if rtl {
            -x
        } else {
            x
        };
        let y = if range.end.1 <= range.start.1 { 0.0 } else { y };
        self.glide = Fling::of_a_finger(now, (x, y)).map(|fling| Glide {
            node,
            fling,
            applied: (0, 0),
            generation: holder.generation(&self.state),
            timer: crate::clock::after(TICK, || {}),
        });
    }

    /// Move what glides to where it is now; whether it moved. It ends at
    /// its edge, below a modal layer opened since, or once the app or
    /// another scroll moved it. Run as each frame starts.
    pub fn glide(&mut self, frame: &Frame) -> bool {
        let Some(g) = &self.glide else { return false };
        let (fling, applied, generation, timer) = (g.fling, g.applied, g.generation, g.timer);
        let at = g.node.find(frame).filter(|&i| self.reaches_scroll(frame, i));
        let found = at.and_then(|i| Some((i, laid_scroll(frame.node(i)?)?, Holder::of(frame, i)?)));
        let Some((i, scroll, holder)) = found else {
            self.stop_glide();
            return false;
        };
        if holder.generation(&self.state) != generation {
            self.stop_glide();
            return false;
        }
        let now = crate::clock::frame_nanos();
        let carried = fling.at(now);
        let step = motion::sub2(carried, applied);
        let next = scroll.user_range().clamp(motion::add2(scroll.pos, step));
        let moved = motion::sub2(next, scroll.pos);
        if moved != (0, 0) {
            self.scroll_by(frame, i, moved, true);
        }
        let generation = holder.generation(&self.state);
        if moved != (0, 0) {
            // Its own redraw follows from the move.
            let _redraw = self.dismiss_scrolled(frame, i);
        }
        crate::clock::cancel(timer);
        let at_its_edge = step != (0, 0) && moved == (0, 0);
        if !fling.moving(now) || at_its_edge {
            self.glide = None;
        } else if let Some(g) = &mut self.glide {
            g.applied = carried;
            g.generation = generation;
            g.timer = crate::clock::after(TICK, || {});
        }
        moved != (0, 0)
    }

    pub(super) fn stop_glide(&mut self) {
        if let Some(g) = self.glide.take() {
            crate::clock::cancel(g.timer);
        }
    }

    /// Whether container `i` glides.
    pub(super) fn glides(&self, frame: &Frame, i: usize) -> bool {
        self.glide.as_ref().is_some_and(|g| g.node.find(frame) == Some(i))
    }

    /// A finger went down on `h`: a container gliding under it stops there.
    /// Whether it caught one that still moved, so that this press is no tap,
    /// as on a phone's own lists.
    pub(super) fn catch_glide(&mut self, frame: &Frame, h: usize) -> bool {
        let Some(g) = &self.glide else { return false };
        let Some(i) = g.node.find(frame) else { return false };
        if !frame.ancestors(h).any(|a| a == i) {
            return false;
        }
        let (x, y) = g.fling.velocity_at(crate::clock::current_nanos());
        self.stop_glide();
        x.hypot(y) > CRAWL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    #[test]
    fn a_finger_that_rests_before_it_lifts_does_not_glide() {
        let mut p = Pulled::default();
        for i in 1..=10_u64 {
            p.record(i.saturating_mul(10).saturating_mul(MS), (0.0, 10.0));
        }
        let (x, y) = p.speed(100 * MS);
        assert!(x == 0.0 && (y - 1000.0).abs() < 0.1, "10 px each 10 ms: {y}");
        let slowed = p.speed(150 * MS).1;
        assert!((400.0..600.0).contains(&slowed), "rested 50 ms: {slowed}");
        assert_eq!(p.speed(201 * MS), (0.0, 0.0), "rested 101 ms");
        assert_eq!(Pulled::default().speed(MS), (0.0, 0.0));
    }

    #[test]
    fn moves_told_all_at_once_are_no_speed() {
        let mut p = Pulled::default();
        p.record(MS, (0.0, 10.0));
        p.record(MS, (0.0, 300.0));
        assert_eq!(p.speed(MS), (0.0, 0.0));
        assert_eq!(p.speed(2 * MS), (0.0, FASTEST));
    }
}
