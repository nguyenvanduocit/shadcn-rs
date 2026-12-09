//! Spans (ADR-0051 §3.4): a drop guard per timed op on a fixed stack of
//! [`MAX_DEPTH`], charging self time (the span's time minus its timed
//! children's) to the op's key in the frame's [`Tally`].
//!
//! The stack and the tally sit in separate cells. The stack's borrow is
//! held only inside [`Profiler`]'s own steps, never across user code, so a
//! handler that writes and opens spans inside a span nests, and a guard
//! always pops its frame, even while an attribution view
//! ([`Profiler::entries`]) holds the tally (class 2): only that op's charge
//! is refused then, and counted as busy. A panic unwinds the guards in
//! order, so the stack and the tally stay consistent (class 1). A guard
//! dropped out of order (a guard leaked with `mem::forget` above it, which
//! the threat model calls hostile) is repaired at the next exit and counted
//! in [`Faults`], never a panic; the span that absorbs the discarded ones
//! is charged their time less what their children were already charged, so
//! each nanosecond is charged once.
//!
//! Time is a measurement, never an input: it is read from the real clock
//! ([`crate::clock::nanos`]) because a UI turn pins the frame clock to one
//! sample, and it only ever reaches the tally, never app code, so a replay
//! stays deterministic.

use std::cell::{Cell, Ref, RefCell};

use super::tally::{Entry, Tally};
use super::{Key, OPS};

/// The deepest the span stack goes. A span past it is counted, not timed.
pub(crate) const MAX_DEPTH: usize = 64;

/// What went wrong while charging, counted, never a panic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Faults {
    /// Spans opened past [`MAX_DEPTH`]: counted, not timed.
    pub(crate) deep: u32,
    /// Spans closed out of order: the spans above them were discarded untimed.
    pub(crate) lost: u32,
    /// Charges that found the tally borrowed (a reader holding [`Profiler::entries`]).
    pub(crate) busy: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Open {
    key: Key,
    /// The tally entry, valid while `epoch` is the tally's; `None` if the
    /// tally was borrowed when the span opened (touched when it closes).
    entry: Option<usize>,
    epoch: u32,
    /// The guard's serial: a guard exits only its own frame.
    serial: u32,
    start: u64,
    /// The time of the timed spans closed under it.
    children: u64,
}

#[derive(Debug)]
struct Stack {
    open: Vec<Open>,
    faults: Faults,
    serial: u32,
}

/// A thread's profiler: its frame's tally and its span stack, allocated in
/// full by [`Profiler::new`].
#[derive(Debug)]
pub(crate) struct Profiler {
    tally: RefCell<Tally>,
    stack: RefCell<Stack>,
    /// The clock spans read, nanoseconds.
    now: fn() -> u64,
    /// Charges that found the tally borrowed (kept outside the borrow).
    busy: Cell<u32>,
    /// This frame's tally touches (a key found or made, an entry charged)
    /// and timed ops closed: what D300's added time is counted in.
    touches: Cell<u64>,
    timed: Cell<u64>,
    /// The last tally epoch given out: each reset and each swap-in takes
    /// the next, so an open span's entry index is never read against
    /// another tally than the one it was taken in.
    epochs: Cell<u32>,
}

/// A tally held apart from the profiler, with its counts: another
/// window's frame so far (FIELD-WIRE r2, class 16), swapped in while that
/// window's code runs ([`Profiler::swap`]).
#[derive(Debug)]
pub(crate) struct Held {
    tally: Tally,
    touches: u64,
    timed: u64,
}

impl Held {
    /// An empty one, its tally allocated in full.
    pub(crate) fn new() -> Self {
        Self {
            tally: Tally::new(),
            touches: 0,
            timed: 0,
        }
    }

    /// Whether it holds nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.tally.entries().is_empty() && self.touches == 0 && self.timed == 0
    }

    /// Drop what it holds (its buffers kept).
    pub(crate) fn clear(&mut self) {
        self.tally.reset();
        self.touches = 0;
        self.timed = 0;
    }
}

/// An open op, held apart from its profiler (FIELD-WIRE): what
/// [`Profiler::open`] gives and [`Profiler::close`] takes, so a guard that
/// reaches the profiler through thread state, not a borrow, can hold one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Token {
    key: Key,
    /// Its place on the stack, from 1; 0 when it is counted only.
    depth: u8,
    serial: u32,
    flags: u16,
    unchanged: bool,
}

impl Token {
    /// Record the op's outcome: its result equalled what it replaced (§3.3).
    pub(crate) fn unchanged(&mut self, unchanged: bool) {
        self.unchanged = unchanged;
    }

    /// Mark the op [`super::RESIDENT`] or [`super::ENTERING`].
    pub(crate) fn flag(&mut self, flags: u16) {
        self.flags |= flags;
    }
}

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

fn real_now() -> u64 {
    crate::clock::nanos(std::time::Instant::now())
}

impl Profiler {
    /// A profiler on the real clock.
    pub(crate) fn new() -> Self {
        Self::with_clock(real_now)
    }

    /// A profiler on `now` (tests pass a clock of their own).
    pub(crate) fn with_clock(now: fn() -> u64) -> Self {
        Self {
            tally: RefCell::new(Tally::new()),
            stack: RefCell::new(Stack {
                open: Vec::with_capacity(MAX_DEPTH),
                faults: Faults::default(),
                serial: 0,
            }),
            now,
            busy: Cell::new(0),
            touches: Cell::new(0),
            timed: Cell::new(0),
            epochs: Cell::new(0),
        }
    }

    /// The next tally epoch ([`Self::epochs`]).
    fn next_epoch(&self) -> u32 {
        let e = self.epochs.get().wrapping_add(1);
        self.epochs.set(e);
        e
    }

    /// Swap the frame's tally and counts with `held`'s: what is charged
    /// from now on is `held`'s, and what was is held. Spans stay open
    /// across it (their time is time, whoever's tally they close in); one
    /// that closes in another tally than it opened in is charged by key.
    /// `false`, nothing swapped, while a view holds the tally.
    pub(crate) fn swap(&self, held: &mut Held) -> bool {
        let Ok(mut tally) = self.tally.try_borrow_mut() else {
            self.busy();
            return false;
        };
        std::mem::swap(&mut *tally, &mut held.tally);
        tally.set_epoch(self.next_epoch());
        held.touches = self.touches.replace(held.touches);
        held.timed = self.timed.replace(held.timed);
        true
    }

    /// Fold `held` into the frame's tally and counts, and empty it.
    pub(crate) fn absorb(&self, held: &mut Held) {
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                tally.absorb(&held.tally);
                self.touches.set(self.touches.get().saturating_add(held.touches));
                self.timed.set(self.timed.get().saturating_add(held.timed));
            }
            Err(_) => self.busy(),
        }
        held.clear();
    }

    /// Open a span for `key`'s op: timed if the op is ([`Op::timed`]),
    /// counted only otherwise. The op is charged when the guard drops.
    pub(crate) fn span(&self, key: Key) -> Span<'_> {
        Span {
            profiler: self,
            token: self.open(key),
        }
    }

    /// [`Self::span`] as a [`Token`]: charged by [`Self::close`].
    pub(crate) fn open(&self, key: Key) -> Token {
        if !key.op.timed() {
            return Token::counted(key);
        }
        let at = (self.now)();
        self.enter(key, at)
    }

    /// Charge the op `token` opened ([`Self::open`]), once.
    pub(crate) fn close(&self, token: &Token) {
        self.exit(token);
    }

    /// Count `n` ops of `key` that are not timed, `unchanged` of them waste.
    pub(crate) fn count(&self, key: Key, flags: u16, n: u32, unchanged: u32) {
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                self.touched();
                tally.charge(key, flags, n, unchanged, None);
            }
            Err(_) => self.busy(),
        }
    }

    /// This frame's tally touches: each key found or made and each charge.
    pub(crate) fn touches(&self) -> u64 {
        self.touches.get()
    }

    /// This frame's timed ops closed.
    pub(crate) fn timed(&self) -> u64 {
        self.timed.get()
    }

    fn touched(&self) {
        self.touches.set(self.touches.get().saturating_add(1));
    }

    /// The span stack's depth now.
    pub(crate) fn depth(&self) -> usize {
        self.stack.try_borrow().map_or(0, |s| s.open.len())
    }

    /// This frame's entries, in first-touch order: the attribution view
    /// (§3.5). While it is held, charges are refused and counted as busy;
    /// spans still open and close.
    pub(crate) fn entries(&self) -> Option<Ref<'_, [Entry]>> {
        self.tally.try_borrow().ok().map(|t| Ref::map(t, Tally::entries))
    }

    /// Ops this frame in folded entries.
    pub(crate) fn folded(&self) -> u32 {
        self.tally.try_borrow().map_or(0, |t| t.folded())
    }

    /// What went wrong so far.
    pub(crate) fn faults(&self) -> Faults {
        let mut faults = self.stack.try_borrow().map_or(Faults::default(), |s| s.faults);
        faults.busy = faults.busy.saturating_add(self.busy.get());
        faults
    }

    /// Start the next frame: the tally is cleared; open spans stay open and
    /// charge the new frame when they close.
    pub(crate) fn reset(&self) {
        self.touches.set(0);
        self.timed.set(0);
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                tally.reset();
                tally.set_epoch(self.next_epoch());
            }
            Err(_) => self.busy(),
        }
    }

    fn enter(&self, key: Key, start: u64) -> Token {
        let Ok(mut stack) = self.stack.try_borrow_mut() else {
            // Unreachable: the stack is borrowed only inside these steps.
            self.busy();
            return Token::counted(key);
        };
        let stack = &mut *stack;
        if stack.open.len() >= MAX_DEPTH {
            stack.faults.deep = stack.faults.deep.saturating_add(1);
            return Token::counted(key);
        }
        // First touch at the start: entries list in execution order. A
        // borrowed tally (a view alive) defers the touch to the close.
        let (entry, epoch) = match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                self.touched();
                (Some(tally.touch(key)), tally.epoch())
            }
            Err(_) => (None, 0),
        };
        stack.serial = stack.serial.wrapping_add(1);
        let serial = stack.serial;
        stack.open.push(Open {
            key,
            entry,
            epoch,
            serial,
            start,
            children: 0,
        });
        let depth = u8::try_from(stack.open.len()).unwrap_or(u8::MAX);
        Token {
            key,
            depth,
            serial,
            flags: 0,
            unchanged: false,
        }
    }

    fn exit(&self, span: &Token) {
        if span.depth == 0 {
            // Counted only: not timed, past the depth, or refused at entry.
            self.count(span.key, span.flags, 1, u32::from(span.unchanged));
            return;
        }
        let end = (self.now)();
        let Some((open, own)) = self.pop(span, end) else {
            // Already discarded by an out-of-order exit below it: counted, untimed.
            self.count(span.key, span.flags, 1, u32::from(span.unchanged));
            return;
        };
        let Ok(mut tally) = self.tally.try_borrow_mut() else {
            self.busy();
            return;
        };
        let entry = match open.entry {
            Some(at) if open.epoch == tally.epoch() => at,
            _ => tally.touch(open.key),
        };
        self.touched();
        self.timed.set(self.timed.get().saturating_add(1));
        tally.charge_at(entry, span.flags, 1, u32::from(span.unchanged), Some(own));
    }

    /// Pop `span`'s own frame (repairing the stack above it) and its self
    /// time; `None` if its frame was already discarded. Never fails on a
    /// borrowed tally: the stack is its own cell.
    fn pop(&self, span: &Token, end: u64) -> Option<(Open, u64)> {
        let Ok(mut stack) = self.stack.try_borrow_mut() else {
            self.busy();
            return None;
        };
        let stack = &mut *stack;
        let depth = usize::from(span.depth);
        let at = depth.checked_sub(1)?;
        if stack.open.get(at).is_none_or(|o| o.serial != span.serial) {
            return None;
        }
        if stack.open.len() > depth {
            // The discarded spans' own time goes to this one; what their
            // children were charged is already charged.
            let lost = stack.open.len().saturating_sub(depth);
            let charged = stack
                .open
                .iter()
                .skip(depth)
                .fold(0u64, |n, o| n.saturating_add(o.children));
            stack.faults.lost = stack
                .faults
                .lost
                .saturating_add(u32::try_from(lost).unwrap_or(u32::MAX));
            stack.open.truncate(depth);
            if let Some(own) = stack.open.last_mut() {
                own.children = own.children.saturating_add(charged);
            }
        }
        let open = stack.open.pop()?;
        let took = end.saturating_sub(open.start);
        let own = took.saturating_sub(open.children);
        if let Some(parent) = stack.open.last_mut() {
            parent.children = parent.children.saturating_add(took);
        }
        Some((open, own))
    }

    #[cold]
    #[inline(never)]
    fn busy(&self) {
        self.busy.set(self.busy.get().saturating_add(1));
    }
}

/// An open op: charged to its key when dropped (also by a panic's unwind).
#[derive(Debug)]
#[must_use = "a span charges its op when dropped: hold it for the op's duration"]
pub(crate) struct Span<'a> {
    profiler: &'a Profiler,
    token: Token,
}

impl Token {
    fn counted(key: Key) -> Self {
        Self {
            key,
            depth: 0,
            serial: 0,
            flags: 0,
            unchanged: false,
        }
    }
}

impl Span<'_> {
    /// Record the op's outcome: its result equalled what it replaced (§3.3).
    pub(crate) fn unchanged(&mut self, unchanged: bool) {
        self.token.unchanged(unchanged);
    }

    /// Mark the op [`super::RESIDENT`] or [`super::ENTERING`].
    pub(crate) fn flag(&mut self, flags: u16) {
        self.token.flag(flags);
    }
}

impl Drop for Span<'_> {
    fn drop(&mut self) {
        self.profiler.exit(&self.token);
    }
}

/// Ops a span times are a subset of [`OPS`].
const _: () = assert!(OPS.len() <= 64 && MAX_DEPTH < 255);

#[cfg(test)]
pub(super) fn timed_ops() -> usize {
    OPS.iter().filter(|op| op.timed()).count()
}
