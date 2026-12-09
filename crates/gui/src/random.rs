//! Randomness, the one way a component gets it (ADR-0028, "What lands at
//! K4a"): as time comes only through [`crate::clock`], a random number
//! comes only through here, so a test, a Scenario or a replay can fix it
//! ([`seed`]) and a check draws without moving the live sequence.
//!
//! The generator is SplitMix64 (Steele, Lea and Flood, "Fast splittable
//! pseudorandom number generators", OOPSLA 2014): one `u64` of state, every
//! value of it a valid state, equidistributed over its period of 2^64. It is
//! not for secrets.

use std::cell::Cell;

pub(crate) use seeded::Rng;

pub(crate) mod seeded {
    /// An independent SplitMix64 sequence for reproducible tests and scripted input.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Rng(u64);

    impl Rng {
        /// Start an independent sequence. Reusing the seed reproduces every draw.
        #[must_use]
        pub fn new(seed: u64) -> Self {
            Self(seed)
        }

        /// Advance this sequence and return its next 64 bits.
        pub fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(super::STEP);
            super::mix(self.0)
        }

        /// A number below `n` (0 when `n` is 0).
        pub fn below(&mut self, n: u64) -> u64 {
            super::sample_below(n, || self.next_u64())
        }

        /// An index below `n` (0 when `n` is 0).
        pub fn index(&mut self, n: usize) -> usize {
            usize::try_from(self.below(u64::try_from(n).unwrap_or(u64::MAX))).unwrap_or(0)
        }

        /// A number in `0..1`.
        pub fn unit(&mut self) -> f32 {
            // 24 bits: what an f32 holds exactly.
            let bits = u32::try_from(self.next_u64() >> 40).unwrap_or(0);
            crate::convert::u32_to_f32(bits) / 16_777_216.0
        }

        /// True with probability `p`.
        #[cfg(any(test, feature = "testing"))]
        pub fn chance(&mut self, p: f32) -> bool {
            self.unit() < p
        }

        /// Choose one element, returning `None` for an empty slice.
        pub fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
            let i = self.index(from.len());
            from.get(i)
        }
    }
}

crate::engine::engine_local! {
    /// The generator's state; `None` until the first draw or [`seed`]. A
    /// fork draws from a copy and the live sequence is as before it.
    [Fork] static STATE: Cell<Option<u64>> = const { Cell::new(None) };
    [Fork] static REPLAY_STATE: Cell<(u64, Option<u64>)> = const { Cell::new((0, None)) };
}

/// The seed a sequence with none set starts at: made once for the process,
/// by the first draw anywhere (live or in a fork), never changed. A check
/// that draws first and the live draw it stands for so start at the same
/// state (an engine-local would give a fork that touched it first a
/// stand-in of its own).
static ORIGIN: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// The seed a sequence with none set starts at ([`ORIGIN`]).
pub(crate) fn origin() -> u64 {
    crate::field::replay::origins().map_or_else(|| *ORIGIN.get_or_init(fresh), |origin| origin.seed)
}

/// Start the sequence of this thread's engine at `seed`: the same seed
/// gives the same draws, in every build.
pub fn seed(seed: u64) {
    if let Some(origin) = crate::field::replay::origins() {
        REPLAY_STATE.with(|s| s.set((origin.id, Some(seed))));
    } else {
        STATE.with(|s| s.set(Some(seed)));
    }
}

/// A seed no run shares: the process's hasher keys, which the standard
/// library takes from the system once per thread.
#[expect(
    clippy::disallowed_types,
    reason = "sample process entropy at the recorded random seed boundary"
)]
fn fresh() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(0x9e37_79b9_7f4a_7c15);
    h.finish()
}

const STEP: u64 = 0x9e37_79b9_7f4a_7c15;

/// The next 64 random bits.
#[must_use]
pub fn next_u64() -> u64 {
    let state = if let Some(origin) = crate::field::replay::origins() {
        REPLAY_STATE.with(|slot| {
            let (id, previous) = slot.get();
            let start = previous.filter(|_| id == origin.id).unwrap_or(origin.seed);
            let next = start.wrapping_add(STEP);
            slot.set((origin.id, Some(next)));
            next
        })
    } else {
        STATE.with(|slot| {
            let next = slot
                .get()
                .unwrap_or_else(|| *ORIGIN.get_or_init(fresh))
                .wrapping_add(STEP);
            slot.set(Some(next));
            next
        })
    };
    mix(state)
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ z.wrapping_shr(30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ z.wrapping_shr(27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ z.wrapping_shr(31)
}

/// A number in `0..n`, each equally likely (Lemire's multiply-shift, its
/// rare biased draws rejected); `0` for `n == 0`.
#[must_use]
pub fn below(n: u64) -> u64 {
    sample_below(n, next_u64)
}

fn sample_below(n: u64, mut draw: impl FnMut() -> u64) -> u64 {
    if n == 0 {
        return 0;
    }
    // `n` is not 0 here: the remainder is defined.
    let threshold = n.wrapping_neg().checked_rem(n).unwrap_or(0);
    loop {
        let wide = u128::from(draw()).wrapping_mul(u128::from(n));
        let low = u64::try_from(wide & u128::from(u64::MAX)).unwrap_or(u64::MAX);
        if low >= threshold {
            return u64::try_from(wide.wrapping_shr(64)).unwrap_or(0);
        }
    }
}

/// A number in `[0, 1)`, its 53 bits uniform.
#[must_use]
pub fn unit() -> f64 {
    /// 2^-53.
    const STEP: f64 = 1.0 / 9_007_199_254_740_992.0;
    // The top 53 bits of one draw, as a high 32 and a low 21.
    let draw = next_u64();
    let high = u32::try_from(draw.wrapping_shr(32)).unwrap_or(0);
    let low = u32::try_from(draw.wrapping_shr(11) & 0x1f_ffff).unwrap_or(0);
    (f64::from(high) * 2_097_152.0 + f64::from(low)) * STEP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_and_replay_generators_agree() {
        for initial in [0, 1, u64::MAX] {
            let mut local = super::Rng::new(initial);
            super::seed(initial);
            for bound in [0, 1, 2, 17, (1_u64 << 63) + 1, u64::MAX] {
                assert_eq!(local.next_u64(), super::next_u64());
                assert_eq!(local.below(bound), super::below(bound));
            }
        }
    }

    #[test]
    fn a_seed_gives_the_same_draws() {
        seed(7);
        let a: Vec<u64> = (0..4).map(|_| next_u64()).collect();
        seed(7);
        let b: Vec<u64> = (0..4).map(|_| next_u64()).collect();
        assert_eq!(a, b);
        seed(8);
        assert_ne!(next_u64(), a[0]);
    }

    /// SplitMix64's published first output for seed 0.
    #[test]
    fn it_is_splitmix64() {
        seed(0);
        assert_eq!(next_u64(), 0xe220_a839_7b1d_cdaf);
    }

    #[test]
    fn below_and_unit_stay_in_range() {
        seed(3);
        for n in [1_u64, 2, 3, 10, u64::MAX] {
            for _ in 0..200 {
                assert!(below(n) < n);
            }
        }
        assert_eq!(below(0), 0);
        for _ in 0..1000 {
            let u = unit();
            assert!((0.0..1.0).contains(&u), "{u}");
        }
    }

    /// With no seed set, two checks and the first live draw agree: the
    /// first seed is made once, never once per fork (Codex K4g r1 3).
    #[cfg(debug_assertions)]
    #[test]
    fn codex_first_draw() {
        let a = crate::testing::in_check(next_u64);
        let b = crate::testing::in_check(next_u64);
        let live = next_u64();
        assert_eq!((a, b), (live, live));
    }

    /// A check draws from a copy: the live sequence goes on as if it had
    /// not drawn.
    #[cfg(debug_assertions)]
    #[test]
    fn a_check_leaves_the_live_sequence() {
        seed(11);
        let live = next_u64();
        seed(11);
        let checked = crate::testing::in_check(next_u64);
        assert_eq!(checked, live, "the check drew the next value");
        assert_eq!(next_u64(), live, "and the live sequence did not move");
    }
}
