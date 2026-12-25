//! Merge the two feed streams before any finished record reaches the sender.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use gui::observe::ScrollGesture;
use gui::profile::{Feed, Handled, Joiner, Shows};

use crate::encode::{Head, Present};

const HOLD_FRAMES: usize = 64;
/// How long a frame waits for its present before any wake releases it unjoined.
const HOLD_NS: u64 = 1_000_000_000;

struct Waiting {
    head: Head,
    block: Vec<u8>,
    seqs: Vec<u32>,
    truncated: bool,
}

#[derive(Default)]
pub(crate) struct Frames {
    waiting: VecDeque<Waiting>,
    // Commits can reach the compositor before the UI publishes its block.
    // Retain one second of candidates even when the current UI drain is empty.
    presents: VecDeque<Arc<Present>>,
    joiner: Joiner,
}

impl Frames {
    pub(crate) fn push(&mut self, head: Head, block: &[u8], handled: &Handled<'_>) {
        self.waiting.push_back(Waiting {
            head,
            block: block.to_vec(),
            seqs: handled.seqs.to_vec(),
            truncated: handled.truncated,
        });
    }

    pub(crate) fn present(&mut self, mut present: Present, shows: &Shows<'_>) -> Arc<Present> {
        self.joiner.shown(&mut present.header, shows);
        let present = Arc::new(present);
        self.presents.push_back(Arc::clone(&present));
        present
    }

    /// When to wake for the held frames if nothing else does: once the newest has been held [`HOLD_NS`], so frames
    /// held together are released by one wake, and no later than twice that after the oldest, so a steady stream
    /// cannot put it off. Held presents ask for no wake: what they say is already delivered, and the next
    /// [`Self::finish`] drops the expired ones.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        let oldest = self.waiting.front()?.head.t0_ns;
        let newest = self
            .waiting
            .iter()
            .fold(oldest, |at, waiting| at.max(waiting.head.t0_ns));
        let last = oldest.saturating_add(HOLD_NS.saturating_mul(2));
        Some(gui::clock::instant_of(newest.saturating_add(HOLD_NS).min(last)))
    }

    pub(crate) fn oldest(&self) -> Option<u64> {
        self.waiting.front().map(|waiting| waiting.head.t0_ns)
    }

    pub(crate) fn gestures(&mut self, feed: &mut Feed, slow: &mut Vec<ScrollGesture>) {
        feed.gestures(|gesture| {
            if self.joiner.gesture(gesture) {
                slow.push(*gesture);
            }
        });
    }

    pub(crate) fn finish(&mut self, now_ns: u64, closed: bool) -> Vec<Vec<u8>> {
        let mut finished = Vec::new();
        while let Some(waiting) = self.waiting.front_mut() {
            let head = waiting.head;
            let mut joined = false;
            if head.commit != 0 {
                while let Some(present) = self.presents.front() {
                    let mut shows = Shows::new(&present.members, present.interval_ns, present.gesture);
                    shows.drawn = present.drawn;
                    let handled = Handled::new(&waiting.seqs, waiting.truncated);
                    if self
                        .joiner
                        .join(&mut waiting.block, &present.header, &shows, &handled)
                        .is_some()
                    {
                        joined = true;
                        // Several queued UI commits can be covered by this one present.
                        break;
                    }
                    self.presents.pop_front();
                }
            }
            if !joined
                && !closed
                && head.commit != 0
                && now_ns.saturating_sub(head.t0_ns) < HOLD_NS
                && self.waiting.len() <= HOLD_FRAMES
            {
                break;
            }
            if let Some(mut waiting) = self.waiting.pop_front() {
                if !joined {
                    self.joiner.unshown(&mut waiting.block);
                }
                finished.push(waiting.block);
            }
        }
        while self
            .presents
            .front()
            .is_some_and(|present| now_ns.saturating_sub(present_time(present)) >= HOLD_NS)
        {
            self.presents.pop_front();
        }
        finished
    }
}

fn present_time(present: &Present) -> u64 {
    present.shown_ns().max(present.drawing_ns())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn field_detect_seeded_attempts_join_queued_frames_once() {
        for seed in 1_u64..=64 {
            let mut queue = Frames::default();
            let mut commit = 0_u64;
            let mut state = seed;
            for _ in 0..64 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let first = commit + 1;
                commit += 2 + (state >> 32) % 3;
                let first_attempt = 1 + (state >> 32) % 1000;
                let retry = 1 + (state >> 24) % 128;
                let encoded = first_attempt + retry;
                let atlas = (state >> 16) % 512;
                let push = |queue: &mut Frames| {
                    let mut block = testkit::block(10, 0, 0, 0, 0);
                    for ui in first..=commit {
                        block[16..24].copy_from_slice(&ui.to_le_bytes());
                        queue.push(Head::read(&block).unwrap(), &block, &Handled::default());
                    }
                };
                let early = state & 1 == 0;
                if early {
                    push(&mut queue);
                }
                let attempts = [(0, 0_u64, None), (1, 300, Some(encoded)), (2, 310, None)];
                for (index, (flags, shown, charge)) in attempts.into_iter().enumerate() {
                    let mut header = [0; crate::encode::PRESENT_BYTES];
                    header[0] = 2;
                    header[1] = flags;
                    let sequence = u32::try_from(commit * 3 + u64::try_from(index).unwrap()).unwrap();
                    header[56..60].copy_from_slice(&sequence.to_le_bytes());
                    header[8..16].copy_from_slice(&commit.to_le_bytes());
                    header[48..56].copy_from_slice(&shown.to_le_bytes());
                    let mut shows = Shows::new(&[], 16_000_000, None);
                    shows.drawn = charge.map(|n| {
                        let mut counts = gui::profile::DrawnCounts::default();
                        counts.encoded = n;
                        counts.atlas_bytes = atlas;
                        counts
                    });
                    queue.present(Present::read(&header, &shows).unwrap(), &shows);
                    if shown == 0 {
                        assert!(queue.finish(300, false).is_empty());
                    }
                }
                if !early {
                    push(&mut queue);
                }
                let finished = queue.finish(320, false);
                assert_eq!(finished.len(), usize::try_from(commit - first + 1).unwrap());
                for (ui, block) in (first..=commit).zip(finished) {
                    let actual = u32::from_le_bytes(block[204..208].try_into().unwrap());
                    let actual_atlas = u32::from_le_bytes(block[212..216].try_into().unwrap());
                    let expected = if ui == commit {
                        (first_attempt + retry, atlas)
                    } else {
                        (0, 0)
                    };
                    assert_eq!((u64::from(actual), u64::from(actual_atlas)), expected, "seed {seed}");
                }
            }
        }
    }

    /// A compositor-only scroll: presents and no frame. None asks for a wake, and the next one drops the expired.
    #[test]
    fn presents_alone_arm_no_wake() {
        let mut queue = Frames::default();
        let shows = Shows::new(&[], 8_333_333, None);
        for sequence in 1..=120_u32 {
            let shown = u64::from(sequence) * 8_333_333;
            let mut header = [0; crate::encode::PRESENT_BYTES];
            header[0] = 2;
            header[48..56].copy_from_slice(&shown.to_le_bytes());
            header[56..60].copy_from_slice(&sequence.to_le_bytes());
            queue.present(Present::read(&header, &shows).unwrap(), &shows);
            assert_eq!(queue.deadline(), None);
        }
        assert!(queue.finish(HOLD_NS + 8_333_333, false).is_empty());
        assert_eq!(queue.presents.len(), 119);
        assert!(queue.finish(3 * HOLD_NS, false).is_empty());
        assert!(queue.presents.is_empty());
    }

    fn hold(queue: &mut Frames, t0_ns: u64) {
        let mut block = testkit::block(t0_ns, 0, 0, 0, 0);
        block[16..24].copy_from_slice(&1_u64.to_le_bytes());
        queue.push(Head::read(&block).unwrap(), &block, &Handled::default());
    }

    /// Frames held at different times within a second are released by one wake.
    #[test]
    fn frames_held_together_are_released_by_one_wake() {
        let mut queue = Frames::default();
        for t0 in [0, 300_000_000, 900_000_000] {
            hold(&mut queue, t0);
        }
        let at = 900_000_000 + HOLD_NS;
        assert_eq!(queue.deadline(), Some(gui::clock::instant_of(at)));
        assert_eq!(queue.finish(at, false).len(), 3);
        assert_eq!(queue.deadline(), None);
    }

    /// A steady stream moves the newest frame on for ever: the oldest is still released after twice the hold.
    #[test]
    fn a_steady_stream_cannot_put_the_release_off() {
        const EVERY: u64 = 100_000_000;
        let mut queue = Frames::default();
        for frame in 0..20 {
            hold(&mut queue, frame * EVERY);
        }
        let at = 2 * HOLD_NS;
        assert_eq!(queue.deadline(), Some(gui::clock::instant_of(at)));
        assert_eq!(queue.finish(at, false).len(), 11, "every frame a second old or more");
        assert_eq!(queue.deadline(), Some(gui::clock::instant_of(19 * EVERY + HOLD_NS)));
    }

    #[test]
    fn field_send_b_joins_a_present_drained_before_its_ui_record() {
        let mut queue = Frames::default();
        let mut shows = Shows::new(&[], 16_000_000, None);
        let mut counts = gui::profile::DrawnCounts::default();
        counts.encoded = 173;
        shows.drawn = Some(counts);
        let mut header = [0; crate::encode::PRESENT_BYTES];
        header[0] = 2;
        header[8..16].copy_from_slice(&2_u64.to_le_bytes());
        header[24..32].copy_from_slice(&300_u64.to_le_bytes());
        header[32..40].copy_from_slice(&100_u64.to_le_bytes());
        header[40..48].copy_from_slice(&200_u64.to_le_bytes());
        header[48..56].copy_from_slice(&300_u64.to_le_bytes());
        header[56..60].copy_from_slice(&1_u32.to_le_bytes());
        let present = Present::read(&header, &shows).unwrap();
        queue.present(present, &shows);
        assert!(queue.finish(300, false).is_empty());

        let mut block = testkit::block(10, 0, 0, 0, 0);
        block[16..24].copy_from_slice(&1_u64.to_le_bytes());
        queue.push(Head::read(&block).unwrap(), &block, &Handled::new(&[], false));
        block[16..24].copy_from_slice(&2_u64.to_le_bytes());
        queue.push(Head::read(&block).unwrap(), &block, &Handled::default());
        let finished = queue.finish(400, false);
        assert_eq!(finished.len(), 2);
        // The v2 encoded counter is at byte 204.
        assert_eq!(&finished[0][204..208], &0_u32.to_le_bytes());
        assert_eq!(&finished[1][204..208], &173_u32.to_le_bytes());
        let record = Head::read(&finished[0]).unwrap();
        assert_eq!((record.shown_ns, record.render_ns), (290, 100));
    }

    #[test]
    fn field_send_b_holds_unjoined_frames_only_to_the_bounds() {
        let mut queue = Frames::default();
        let mut block = testkit::block(7, 0, 0, 0, 0);
        block[16..24].copy_from_slice(&1_u64.to_le_bytes());
        // The UI work is long enough to be detected even if it was never shown.
        block[52..56].copy_from_slice(&55_000_000_u32.to_le_bytes());
        let head = Head::read(&block).unwrap();
        for _ in 0..HOLD_FRAMES {
            queue.push(head, &block, &Handled::new(&[], false));
        }
        assert!(queue.finish(8, false).is_empty());
        queue.push(head, &block, &Handled::new(&[], false));
        let finished = queue.finish(8, false);
        assert_eq!(finished.len(), 1);
        assert_eq!(Head::read(&finished[0]).unwrap().detectors & 8, 8);
        assert!(queue.finish(HOLD_NS.saturating_add(6), false).is_empty());
        assert_eq!(queue.finish(HOLD_NS.saturating_add(7), false).len(), HOLD_FRAMES);
        queue.push(head, &block, &Handled::new(&[], false));
        assert_eq!(queue.finish(8, true).len(), 1);
    }
}
