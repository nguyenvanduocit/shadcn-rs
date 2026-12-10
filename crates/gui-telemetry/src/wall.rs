//! Epoch dates of session-monotonic times (R3 of `docs/research-2026-12-10-gpui-hang-journal.md`).
//!
//! Every record's `*_ns` counts on `gui::clock`, which is `Instant`: on macOS it stops while the system sleeps, so
//! "epoch ms at session-monotonic 0" is not one number for a whole session: after a sleep of S every date taken from
//! the first anchor is early by S. A [`Wall`] keeps one anchor per stretch of the session.
//!
//! Its anchors come from the UI thread ([`Wall::anchor`]): `gui::clock` takes the wall epoch again at the first frame
//! after a jump, holding from just past the frame before it, and the record pool sends it ahead of the blocks it
//! dates (`gui::profile::NameDelta::Wall`, review r1 D1). Only a session with no window profiled has none; for it
//! the worker's samples stand in, as follows. It takes a new one when a
//! sample of both clocks parts from the current anchor by more than [`JUMP_MS`]: a sleep, or the system's clock set
//! or slewed. It is the rule `gui::clock::begin_frame` follows for the calendar (`WALL_JUMP`, 1 s), taken on the
//! telemetry worker at each of its wakes instead of at each frame.
//!
//! The new anchor starts just after the previous sample: what the worker saw before the jump keeps the old one, and
//! what it sees from that wake on takes the new one. Session-monotonic times stay what orders records; only dates
//! move. The limit: work done between the worker's last wake before the sleep and the sleep itself (at most one
//! wake period of activity, 250 ms) is dated with the new anchor. A suspend-inclusive clock would close it, and is
//! not needed for dates within a second of the wall clock.
//!
//! Telemetry never runs under a replay (`GUI_REPLAY` switches it off), so reading the system's clock here does not
//! reach what a replay computes.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The jump, in ms, between the anchor and a sample that takes a new anchor (as `gui::clock::WALL_JUMP`).
pub(crate) const JUMP_MS: u64 = 1_000;
/// Most anchors kept: each is a sleep or a clock step. Past it the oldest goes, and its stretch takes the next.
const ANCHORS: usize = 64;

/// Both clocks read together: session-monotonic ns and epoch ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    pub(crate) mono_ns: u64,
    pub(crate) epoch_ms: u64,
}

impl Sample {
    /// The clocks now.
    pub(crate) fn now() -> Self {
        let mono_ns = gui::clock::nanos(Instant::now());
        let epoch_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        Self { mono_ns, epoch_ms }
    }

    /// The epoch ms at session-monotonic 0 this sample implies.
    fn anchor(self) -> u64 {
        self.epoch_ms
            .saturating_sub(self.mono_ns.checked_div(1_000_000).unwrap_or(0))
    }
}

/// Session-monotonic ns to epoch ms, one anchor per stretch between sleeps or clock steps.
#[derive(Clone, Debug)]
pub(crate) struct Wall {
    /// `(from_ns, epoch ms at session-monotonic 0)` for the times from `from_ns` on, by `from_ns`; never empty.
    anchors: Vec<(u64, u64)>,
    /// The last sample's session-monotonic time: a new anchor starts after it.
    seen_ns: u64,
}

impl Wall {
    /// Anchored at `at`, from session-monotonic 0.
    pub(crate) fn new(at: Sample) -> Self {
        Self {
            anchors: vec![(0, at.anchor())],
            seen_ns: at.mono_ns,
        }
    }

    /// Session-monotonic 0 at `epoch_ms`, the clocks not yet sampled again.
    #[cfg(test)]
    pub(crate) fn fixed(epoch_ms: u64) -> Self {
        Self::new(Sample { mono_ns: 0, epoch_ms })
    }

    /// Take a sample of both clocks. A new anchor starts after the previous sample when this one has parted from the
    /// current anchor by more than [`JUMP_MS`].
    pub(crate) fn take(&mut self, at: Sample) {
        let anchor = at.anchor();
        let from = self.seen_ns.saturating_add(1);
        self.seen_ns = self.seen_ns.max(at.mono_ns);
        let Some(last) = self.anchors.last_mut() else {
            self.anchors.push((0, anchor));
            return;
        };
        if last.1.abs_diff(anchor) <= JUMP_MS {
            return;
        }
        if last.0 >= from {
            // A second jump before the session's clock moved on: that stretch runs on the later anchor.
            last.1 = anchor;
        } else {
            self.anchors.push((from, anchor));
        }
        if self.anchors.len() > ANCHORS {
            self.anchors.remove(0);
            if let Some(first) = self.anchors.first_mut() {
                first.0 = 0;
            }
        }
    }

    /// An anchor the UI thread took (`gui::profile::NameDelta::Wall`): it holds for times from `from_ns` on, and
    /// replaces whatever was inferred for them. What the UI thread knows wins over the worker's samples (D1).
    pub(crate) fn anchor(&mut self, from_ns: u64, epoch_ms: u64) {
        self.anchors.retain(|(from, _)| *from < from_ns);
        if self.anchors.last().is_some_and(|(_, anchor)| *anchor == epoch_ms) {
            return;
        }
        self.anchors.push((from_ns, epoch_ms));
        if self.anchors.len() > ANCHORS {
            self.anchors.remove(0);
            if let Some(first) = self.anchors.first_mut() {
                first.0 = 0;
            }
        }
    }

    /// The epoch ms at session-monotonic 0 for times at `at_ns`.
    pub(crate) fn anchor_at(&self, at_ns: u64) -> u64 {
        let after = self.anchors.partition_point(|(from, _)| *from <= at_ns);
        self.anchors
            .get(after.saturating_sub(1))
            .map_or(0, |(_, anchor)| *anchor)
    }

    /// The epoch ms of session-monotonic `at_ns`.
    pub(crate) fn date(&self, at_ns: u64) -> u64 {
        self.anchor_at(at_ns)
            .saturating_add(at_ns.checked_div(1_000_000).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::FakeClock;

    /// Small differences (two clocks read a moment apart, drift under a second) keep the anchor: dates of one stretch
    /// never jitter against each other.
    #[test]
    fn jitter_under_a_second_keeps_the_anchor() {
        let mut clock = FakeClock::new(1_796_000_000_000);
        let mut wall = Wall::new(clock.now());
        clock.run(5_000_000_000);
        clock.drift_ms(900);
        wall.take(clock.now());
        assert_eq!(wall.anchors.len(), 1);
        assert_eq!(wall.date(5_000_000_000), 1_796_000_005_000);
    }

    /// Two jumps before the session's clock moves on leave one anchor for that stretch, and the bound keeps the
    /// newest.
    #[test]
    fn anchors_are_bounded_and_ordered() {
        let mut clock = FakeClock::new(1_796_000_000_000);
        let mut wall = Wall::new(clock.now());
        for _ in 0..(ANCHORS * 2) {
            clock.run(1_000_000_000);
            wall.take(clock.now());
            clock.sleep_ms(10_000);
            wall.take(clock.now());
            clock.sleep_ms(10_000);
            wall.take(clock.now());
        }
        assert_eq!(wall.anchors.len(), ANCHORS);
        assert_eq!(wall.anchors[0].0, 0);
        assert!(wall.anchors.windows(2).all(|w| w[0].0 < w[1].0));
        // What runs after the last sample before the jumps takes the latest anchor; that sample's moment keeps the
        // one before.
        let now = clock.now();
        assert_eq!(
            wall.date(now.mono_ns.saturating_add(1_000_000)),
            now.epoch_ms.saturating_add(1)
        );
        assert_eq!(wall.date(now.mono_ns), now.epoch_ms.saturating_sub(20_000));
    }
}
