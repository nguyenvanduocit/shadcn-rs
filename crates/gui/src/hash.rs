//! Reproducible hash tables for engine state and for app data in engine pieces.
//!
//! The same build and sequence of table operations give the same bucket
//! order. Use a sequence or ordered map when teardown or callbacks need
//! a defined order. App-owned standard maps that the engine never walks
//! follow the app's own ordering and replay rules.

use std::hash::BuildHasher;

pub(crate) const SEED: u64 = 0;

/// A foldhash builder with a fixed seed for the lifetime of the table.
#[derive(Clone, Debug)]
pub struct Fixed(foldhash::fast::FixedState);

impl Default for Fixed {
    fn default() -> Self {
        #[cfg(any(test, feature = "testing"))]
        let seed = crate::testing::hash_seed();
        #[cfg(not(any(test, feature = "testing")))]
        let seed = SEED;
        Self(foldhash::fast::FixedState::with_seed(seed))
    }
}

impl BuildHasher for Fixed {
    type Hasher = foldhash::fast::FoldHasher<'static>;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        self.0.build_hasher()
    }
}

/// A hash map with reproducible bucket order.
#[expect(clippy::disallowed_types, reason = "this alias fixes the hasher to gui::hash::Fixed")]
pub type Map<K, V> = std::collections::HashMap<K, V, Fixed>;

/// A hash set with reproducible bucket order.
#[expect(clippy::disallowed_types, reason = "this alias fixes the hasher to gui::hash::Fixed")]
pub type Set<K> = std::collections::HashSet<K, Fixed>;
