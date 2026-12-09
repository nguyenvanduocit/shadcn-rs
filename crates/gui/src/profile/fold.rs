//! The window's folded profile (ADR-0051 §6): every frame's attribution
//! block folded into stacks keyed `(page, why, phase, site, op)`, off the UI
//! thread. It holds at most [`MAX_HELD`] stacks between clears (stacks
//! first seen past [`MAX_STACKS`] fold on arrival). When the encoding would
//! pass its byte share, the stacks with the least self time fold into
//! `(page, <other>, phase)` (then into `(<other> page, <other>, phase)`)
//! until it fits. A fold moves whole stacks and sums their values: no value
//! is clipped or dropped, and the folds are counted.
//!
//! Encoding: LEB128 varints, `version, folded, stacks`, then per stack in
//! key order `page, why, phase, site, op, count, unchanged, self_ns,
//! max_ns`. The share is measured on this encoding, before any deflate.

use std::collections::BTreeMap;

use super::site::Page;
use super::tally::Entry;
use super::{Cause, Op, Phase, Site};

/// The profile's format version.
const VERSION: u64 = 1;

/// A stack of the profile: a flame graph's leaf path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Stack {
    /// The page.
    pub(crate) page: Page,
    /// Why (the invalidation at the root of the work).
    pub(crate) why: Cause,
    /// The phase.
    pub(crate) phase: Phase,
    /// The component path.
    pub(crate) site: Site,
    /// The op.
    pub(crate) op: Op,
}

/// A stack's totals over the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    /// Ops.
    pub(crate) count: u64,
    /// Of those, unchanged (waste).
    pub(crate) unchanged: u64,
    /// Self time, nanoseconds.
    pub(crate) self_ns: u64,
    /// The worst single op, nanoseconds.
    pub(crate) max_ns: u64,
}

impl Cost {
    fn add(&mut self, other: Cost) {
        self.count = self.count.saturating_add(other.count);
        self.unchanged = self.unchanged.saturating_add(other.unchanged);
        self.self_ns = self.self_ns.saturating_add(other.self_ns);
        self.max_ns = self.max_ns.max(other.max_ns);
    }
}

/// What [`Profile::encode`] wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Encoded {
    /// Bytes written.
    pub(crate) bytes: usize,
    /// Stacks written.
    pub(crate) stacks: usize,
    /// Stacks folded to fit the share (the header's count also holds the
    /// additions folded on arrival, [`Profile::folded`]).
    pub(crate) folded: usize,
}

/// The share cannot hold even the fully folded profile; nothing was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TooSmall {
    /// The bytes the fully folded profile needs.
    pub(crate) needed: usize,
}

/// The distinct stacks a window holds as they are (about 3.5 times what a
/// 10 KB share sends, so encode still chooses by self time).
pub(crate) const MAX_STACKS: usize = 4_096;
/// The `(page, phase)` folds held past [`MAX_STACKS`]; past them, new stacks
/// fold into the `(<other> page, phase)` folds, one per phase.
pub(crate) const MAX_FOLD_STACKS: usize = 1_024;
/// The most stacks a profile ever holds: 5,131. A stack is 12 bytes of key
/// and 32 of cost; with the B-tree's nodes at worst half full that is about
/// 90 bytes a stack, so a window's profile stays under 0.5 MB.
pub(crate) const MAX_HELD: usize = MAX_STACKS + MAX_FOLD_STACKS + super::PHASES.len();

/// A window's profile, bounded in memory ([`MAX_HELD`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Profile {
    stacks: BTreeMap<Stack, Cost>,
    /// Additions that found the profile full and folded on arrival.
    folded: u64,
}

impl Profile {
    /// Fold one frame's attribution entries, on `page`, in. A stack first
    /// seen once [`MAX_STACKS`] are held folds on arrival into `(page,
    /// phase)`, the first fold level of [`Profile::encode`], or past
    /// [`MAX_FOLD_STACKS`] of those into `(<other> page, phase)`; each such
    /// addition is counted, and every total is kept.
    pub(crate) fn add(&mut self, page: Page, entries: &[Entry]) {
        for e in entries {
            let stack = Stack {
                page,
                why: e.key.why,
                phase: e.key.phase,
                site: e.key.site,
                op: e.key.op,
            };
            let cost = Cost {
                count: u64::from(e.count),
                unchanged: u64::from(e.unchanged),
                self_ns: e.self_ns,
                max_ns: e.max_ns,
            };
            let into = self.held(stack);
            self.stacks.entry(into).or_default().add(cost);
        }
    }

    /// Where `stack` is held: itself, or its fold when the profile is full.
    fn held(&mut self, stack: Stack) -> Stack {
        if self.stacks.contains_key(&stack) || self.stacks.len() < MAX_STACKS {
            return stack;
        }
        self.folded = self.folded.saturating_add(1);
        let page = fold_of(stack, 1);
        if self.stacks.contains_key(&page) || self.stacks.len() < MAX_STACKS.saturating_add(MAX_FOLD_STACKS) {
            return page;
        }
        fold_of(stack, 2)
    }

    /// The stacks, in key order.
    pub(crate) fn stacks(&self) -> &BTreeMap<Stack, Cost> {
        &self.stacks
    }

    /// Additions folded on arrival this window.
    pub(crate) fn folded(&self) -> u64 {
        self.folded
    }

    /// Start the next window.
    pub(crate) fn clear(&mut self) {
        self.stacks.clear();
        self.folded = 0;
    }

    /// Encode the profile into `out` (appended) within `share` bytes,
    /// folding the stacks with the least self time first (ties: the greater
    /// key first) until it fits.
    pub(crate) fn encode(&self, share: usize, out: &mut Vec<u8>) -> Result<Encoded, TooSmall> {
        let mut stacks = self.stacks.clone();
        let mut folded = 0usize;
        // The stacks' bytes, kept as stacks fold; the header is added at each check.
        let mut body = stacks
            .iter()
            .fold(0usize, |n, (s, c)| n.saturating_add(stack_size(*s, *c)));
        let fits = |body: usize, stacks: usize, folded: usize| {
            body.saturating_add(header_size(stacks, folded, self.folded)) <= share
        };
        for level in [1u8, 2] {
            if fits(body, stacks.len(), folded) {
                break;
            }
            let mut order: Vec<(Stack, Cost)> = stacks
                .iter()
                .filter(|(s, _)| !is_fold(**s, level))
                .map(|(s, c)| (*s, *c))
                .collect();
            order.sort_by(|a, b| a.1.self_ns.cmp(&b.1.self_ns).then(b.0.cmp(&a.0)));
            for (stack, cost) in order {
                if fits(body, stacks.len(), folded) {
                    break;
                }
                stacks.remove(&stack);
                body = body.saturating_sub(stack_size(stack, cost));
                let into = fold_of(stack, level);
                let mut fold = stacks.get(&into).copied();
                if let Some(old) = fold {
                    body = body.saturating_sub(stack_size(into, old));
                }
                let merged = fold.get_or_insert_with(Cost::default);
                merged.add(cost);
                body = body.saturating_add(stack_size(into, *merged));
                stacks.insert(into, *merged);
                folded = folded.saturating_add(1);
            }
        }
        let size = encoded_size(&stacks, folded, self.folded);
        if size > share {
            return Err(TooSmall { needed: size });
        }
        let start = out.len();
        put_varint(out, VERSION);
        put_varint(out, as_u64(folded).saturating_add(self.folded));
        put_varint(out, as_u64(stacks.len()));
        for (stack, cost) in &stacks {
            put_stack(out, *stack, *cost);
        }
        Ok(Encoded {
            bytes: out.len().saturating_sub(start),
            stacks: stacks.len(),
            folded,
        })
    }
}

fn is_fold(stack: Stack, level: u8) -> bool {
    stack.site == Site::OTHER
        && stack.why == Cause::UNKNOWN
        && stack.op == Op::Other
        && (level == 1 || stack.page == Page::OTHER)
}

fn fold_of(stack: Stack, level: u8) -> Stack {
    let page = if level == 1 { stack.page } else { Page::OTHER };
    Stack {
        page,
        why: Cause::UNKNOWN,
        phase: stack.phase,
        site: Site::OTHER,
        op: Op::Other,
    }
}

fn as_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The header's bytes: the folded count is the encode's folds plus those on arrival.
fn header_size(stacks: usize, folded: usize, on_arrival: u64) -> usize {
    varint_len(VERSION)
        .saturating_add(varint_len(as_u64(folded).saturating_add(on_arrival)))
        .saturating_add(varint_len(as_u64(stacks)))
}

fn encoded_size(stacks: &BTreeMap<Stack, Cost>, folded: usize, on_arrival: u64) -> usize {
    let header = header_size(stacks.len(), folded, on_arrival);
    stacks
        .iter()
        .fold(header, |n, (s, c)| n.saturating_add(stack_size(*s, *c)))
}

fn stack_fields(stack: Stack, cost: Cost) -> [u64; 9] {
    [
        u64::from(stack.page.raw()),
        u64::from(stack.why.raw()),
        u64::from(stack.phase.code()),
        u64::from(stack.site.raw()),
        u64::from(stack.op.code()),
        cost.count,
        cost.unchanged,
        cost.self_ns,
        cost.max_ns,
    ]
}

fn stack_size(stack: Stack, cost: Cost) -> usize {
    stack_fields(stack, cost)
        .iter()
        .fold(0usize, |n, v| n.saturating_add(varint_len(*v)))
}

fn put_stack(out: &mut Vec<u8>, stack: Stack, cost: Cost) {
    for v in stack_fields(stack, cost) {
        put_varint(out, v);
    }
}

fn varint_len(mut v: u64) -> usize {
    let mut n = 1usize;
    while v >= 0x80 {
        v = v.wrapping_shr(7);
        n = n.saturating_add(1);
    }
    n
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(u8::try_from(v & 0x7F).unwrap_or(0) | 0x80);
        v = v.wrapping_shr(7);
    }
    out.push(u8::try_from(v).unwrap_or(0));
}

/// A LEB128 varint at `at`. At most 10 bytes, and the tenth may carry only
/// bit 63: a value past `u64::MAX` is refused, never wrapped.
fn get_varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *bytes.get(*at)?;
        *at = at.saturating_add(1);
        if shift == 63 && b > 1 {
            return None;
        }
        v |= u64::from(b & 0x7F).checked_shl(shift)?;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// The fewest bytes a stack takes: nine one-byte varints.
const MIN_STACK_BYTES: usize = 9;

/// A profile read back: its stacks in key order and the folds counted.
pub(crate) fn decode_profile(bytes: &[u8]) -> Option<(Vec<(Stack, Cost)>, u64)> {
    let mut at = 0usize;
    if get_varint(bytes, &mut at)? != VERSION {
        return None;
    }
    let folded = get_varint(bytes, &mut at)?;
    let n = usize::try_from(get_varint(bytes, &mut at)?).ok()?;
    // Bounds before reading: the bytes left must hold `n` stacks.
    if n > bytes.len().saturating_sub(at).checked_div(MIN_STACK_BYTES).unwrap_or(0) {
        return None;
    }
    let mut stacks = Vec::with_capacity(n);
    for _ in 0..n {
        let mut f = [0u64; 9];
        for v in &mut f {
            *v = get_varint(bytes, &mut at)?;
        }
        let [page, why, phase, site, op, count, unchanged, self_ns, max_ns] = f;
        let stack = Stack {
            page: Page::from_raw(u16::try_from(page).ok()?),
            why: Cause::from_raw(u32::try_from(why).ok()?)?,
            phase: Phase::from_code(u8::try_from(phase).ok()?)?,
            site: Site::from_raw(u32::try_from(site).ok()?),
            op: Op::from_code(u8::try_from(op).ok()?)?,
        };
        stacks.push((
            stack,
            Cost {
                count,
                unchanged,
                self_ns,
                max_ns,
            },
        ));
    }
    (at == bytes.len()).then_some((stacks, folded))
}
