//! The per-frame tally (ADR-0051 §3.4): a fixed table of [`TALLY_ENTRIES`]
//! entries keyed `(site, phase, op, why)`, in first-touch order, allocated
//! once and reset each frame through the entries it touched.
//!
//! When the table fills, a new key folds instead of being lost (class 13):
//! first into `(<other>, phase, op, why-kind)`, then, once those are spent,
//! into `(<other>, phase, op)` (why unknown), for which a slot per phase and
//! op is reserved. Every op charged is therefore counted exactly once, and
//! the counts of a frame sum to the ops charged in it.

use super::{Cause, FOLDED, Key, OPS, PHASES, SATURATED, Site};

/// The entries a frame's tally holds.
pub(crate) const TALLY_ENTRIES: usize = 1_024;
/// The index's slots: twice the entries, so a probe stays short when full.
const INDEX_SLOTS: usize = 2 * TALLY_ENTRIES;
const EMPTY: u16 = u16::MAX;
/// Slots reserved for the last-level folds, one per `(phase, op)`.
const FINAL_RESERVE: usize = PHASES.len() * OPS.len();
/// Slots for the first-level folds `(<other>, phase, op, why-kind)`.
const KIND_RESERVE: usize = 64;
/// Entries for keys as they are.
const REGULAR: usize = TALLY_ENTRIES - FINAL_RESERVE - KIND_RESERVE;
/// Entries for keys and first-level folds.
const KINDS_UP_TO: usize = TALLY_ENTRIES - FINAL_RESERVE;

/// What a frame charged to one key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Where, why, in which phase, what.
    pub(crate) key: Key,
    /// [`super::RESIDENT`], [`super::ENTERING`], [`SATURATED`], [`FOLDED`], or'ed over its ops.
    pub(crate) flags: u16,
    /// Ops that ran.
    pub(crate) count: u32,
    /// Of those, ops whose result equalled what it replaced (waste).
    pub(crate) unchanged: u32,
    /// Total self time. A live tally holds native ticks in both duration
    /// fields. Published and decoded entries hold nanoseconds.
    pub(crate) self_ns: u64,
    /// The worst single op's self time in the same unit.
    pub(crate) max_ns: u64,
    /// Its slot in the index, so a reset clears only what it touched.
    slot: u16,
}

impl Entry {
    /// Convert a live tally entry's accumulated and worst durations for the frame record.
    pub(super) fn in_nanos(mut self, scale: crate::clock::Timebase) -> Self {
        let total = scale.nanos(self.self_ns);
        let worst = scale.nanos(self.max_ns);
        if total.is_none() || worst.is_none() {
            self.flags |= SATURATED;
        }
        self.self_ns = total.unwrap_or(u64::MAX);
        self.max_ns = worst.unwrap_or(u64::MAX);
        self
    }

    /// An entry as a reader rebuilt it (a decoded block, a test).
    pub(crate) fn of(key: Key, flags: u16, count: u32, unchanged: u32, self_ns: u64, max_ns: u64) -> Self {
        Self {
            key,
            flags,
            count,
            unchanged,
            self_ns,
            max_ns,
            slot: EMPTY,
        }
    }

    /// Add `n` ops, `unchanged` of them waste, self time in ticks (`None` for
    /// counted-only ops). A count past `u32::MAX` is clipped and flagged.
    fn charge(&mut self, flags: u16, n: u32, unchanged: u32, ticks: Option<u64>) {
        let (count, a) = add_u32(self.count, n);
        let (waste, b) = add_u32(self.unchanged, unchanged);
        self.count = count;
        self.unchanged = waste;
        self.flags |= flags;
        if a || b {
            self.flags |= SATURATED;
        }
        if let Some(ticks) = ticks {
            self.self_ns = self.self_ns.saturating_add(ticks);
            self.max_ns = self.max_ns.max(ticks);
        }
    }
}

/// `a + b`, clipped at `u32::MAX`, with whether it clipped.
pub(super) fn add_u32(a: u32, b: u32) -> (u32, bool) {
    match a.checked_add(b) {
        Some(v) => (v, false),
        None => (u32::MAX, true),
    }
}

/// The ops in `entries`' [`FOLDED`] entries (clipped at `u32::MAX`).
pub(crate) fn folded_ops(entries: &[Entry]) -> u32 {
    entries
        .iter()
        .filter(|e| e.flags & FOLDED != 0)
        .fold(0u32, |n, e| n.saturating_add(e.count))
}

/// One frame's charges. Charging allocates nothing: the entries and the
/// index are allocated once, at [`Tally::new`].
#[derive(Debug)]
pub(crate) struct Tally {
    entries: Vec<Entry>,
    index: Vec<u16>,
    /// Bumped by each reset, so an open span knows its entry index went stale.
    epoch: u32,
}

impl Default for Tally {
    fn default() -> Self {
        Self::new()
    }
}

impl Tally {
    /// An empty tally, allocated in full.
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::with_capacity(TALLY_ENTRIES),
            index: vec![EMPTY; INDEX_SLOTS],
            epoch: 0,
        }
    }

    /// This frame's entries, in first-touch order.
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Ops this frame in [`FOLDED`] entries: by definition, never kept
    /// apart from the entries, so it cannot drift from them.
    pub(crate) fn folded(&self) -> u32 {
        folded_ops(&self.entries)
    }

    /// The reset count: an entry index taken before the last reset is stale.
    pub(crate) fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Give it epoch `epoch` (the profiler's, one per reset and swap-in):
    /// an index taken under another is stale here.
    pub(crate) fn set_epoch(&mut self, epoch: u32) {
        self.epoch = epoch;
    }

    /// Fold `other`'s entries into this tally, key by key (folding as a
    /// charge would when it is full): counts, waste and time add, the
    /// longest op is the longer, flags join.
    pub(crate) fn absorb(&mut self, other: &Self) {
        for e in &other.entries {
            let at = self.touch(e.key);
            if let Some(d) = self.entries.get_mut(at) {
                let (count, a) = add_u32(d.count, e.count);
                let (waste, b) = add_u32(d.unchanged, e.unchanged);
                d.count = count;
                d.unchanged = waste;
                d.flags |= e.flags;
                if a || b {
                    d.flags |= SATURATED;
                }
                d.self_ns = d.self_ns.saturating_add(e.self_ns);
                d.max_ns = d.max_ns.max(e.max_ns);
            }
        }
    }

    /// Start the next frame: clear what this one touched.
    pub(crate) fn reset(&mut self) {
        for e in &self.entries {
            if let Some(slot) = self.index.get_mut(usize::from(e.slot)) {
                *slot = EMPTY;
            }
        }
        self.entries.clear();
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// Charge `n` ops of `key`, `unchanged` of them waste, self time in ticks.
    pub(crate) fn charge(&mut self, key: Key, flags: u16, n: u32, unchanged: u32, ticks: Option<u64>) {
        let at = self.touch(key);
        self.charge_at(at, flags, n, unchanged, ticks);
    }

    /// Charge the entry `at` (from [`Tally::touch`] this epoch).
    pub(crate) fn charge_at(&mut self, at: usize, flags: u16, n: u32, unchanged: u32, ticks: Option<u64>) {
        if let Some(e) = self.entries.get_mut(at) {
            e.charge(flags, n, unchanged, ticks);
        }
    }

    /// The entry index `key` is charged to, made if new: the key itself, or
    /// its fold when the table is full.
    pub(crate) fn touch(&mut self, key: Key) -> usize {
        match self.find(key) {
            Ok(at) => at,
            Err(slot) if self.entries.len() < REGULAR => self.insert(key, slot, 0),
            Err(_) => self.touch_fold(key),
        }
    }

    #[cold]
    #[inline(never)]
    fn touch_fold(&mut self, key: Key) -> usize {
        let kind = Key::new(Site::OTHER, key.why.kind_only(), key.phase, key.op);
        match self.find(kind) {
            Ok(at) => return self.mark_folded(at),
            Err(slot) if self.entries.len() < KINDS_UP_TO => return self.insert(kind, slot, FOLDED),
            Err(_) => {}
        }
        let last = Key::new(Site::OTHER, Cause::UNKNOWN, key.phase, key.op);
        match self.find(last) {
            Ok(at) => self.mark_folded(at),
            // At most `FINAL_RESERVE` of these exist, and they are made only
            // past `KINDS_UP_TO`: a slot is always left.
            Err(slot) => self.insert(last, slot, FOLDED),
        }
    }

    /// A fold may land in an entry a real `(<other>, …)` key made: from then
    /// on it holds folded ops, and says so.
    fn mark_folded(&mut self, at: usize) -> usize {
        if let Some(e) = self.entries.get_mut(at) {
            e.flags |= FOLDED;
        }
        at
    }

    fn insert(&mut self, key: Key, slot: usize, flags: u16) -> usize {
        let at = self.entries.len();
        let (Ok(id), Ok(slot16)) = (u16::try_from(at), u16::try_from(slot)) else {
            return at;
        };
        if let Some(s) = self.index.get_mut(slot) {
            *s = id;
        }
        self.entries.push(Entry {
            key,
            flags,
            count: 0,
            unchanged: 0,
            self_ns: 0,
            max_ns: 0,
            slot: slot16,
        });
        at
    }

    /// The entry of `key`, or the empty index slot it would go in.
    fn find(&self, key: Key) -> Result<usize, usize> {
        let mut slot = hash(key);
        for _ in 0..INDEX_SLOTS {
            match self.index.get(slot).copied() {
                Some(EMPTY) | None => return Err(slot),
                Some(at) => {
                    let at = usize::from(at);
                    if self.entries.get(at).is_some_and(|e| e.key == key) {
                        return Ok(at);
                    }
                }
            }
            slot = slot.wrapping_add(1) & (INDEX_SLOTS - 1);
        }
        // Unreachable: the index has twice the slots of the entries.
        Err(0)
    }
}

/// The index slot a key starts its probe at.
fn hash(key: Key) -> usize {
    let small = u64::from(key.phase.code()).wrapping_shl(8) | u64::from(key.op.code());
    let h = u64::from(key.site.raw()).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(key.why.raw()).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ small.wrapping_mul(0x1656_67B1_9E37_79F9);
    let h = h ^ h.wrapping_shr(29);
    usize::try_from(h & u64::try_from(INDEX_SLOTS - 1).unwrap_or(0)).unwrap_or(0)
}

const _: () = assert!(REGULAR > 0 && KINDS_UP_TO <= TALLY_ENTRIES && INDEX_SLOTS.is_power_of_two());
const _: () = assert!(INDEX_SLOTS < 0xFFFF);

#[cfg(test)]
pub(super) fn regular_capacity() -> usize {
    REGULAR
}

#[test]
fn d317_test_clock_converts_the_completed_tally_at_125_over_3() {
    use super::{Op, Phase, span::Profiler};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NOW: AtomicU64 = AtomicU64::new(0);
    let p = Profiler::with_clock(|| NOW.load(Ordering::Relaxed));
    let key = Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Layout, Op::LayoutRun);
    for end in [1, 3] {
        let token = p.open(key);
        NOW.store(end, Ordering::Relaxed);
        p.close(&token);
    }
    let entries = p.entries().unwrap();
    let wire = entries[0].in_nanos(crate::clock::Timebase(125, 3));
    assert_eq!((wire.count, wire.self_ns, wire.max_ns), (2, 125, 83));
}
