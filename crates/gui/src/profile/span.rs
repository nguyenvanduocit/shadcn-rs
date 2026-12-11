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
//! ([`crate::clock::ticks`]) because a UI turn pins the frame clock to one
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
    /// The clock spans read, in native ticks (a test sets its own,
    /// [`Self::set_clock`]).
    now: Cell<fn() -> u64>,
    /// `now` is a test's scripted clock, not the real one: a layout pass
    /// then runs on this thread alone, so its clock reads keep one order.
    scripted: Cell<bool>,
    /// Charges that found the tally borrowed (kept outside the borrow).
    busy: Cell<u32>,
    /// This frame's tally touches (a key found or made, an entry charged)
    /// and timed ops closed: what D300's added time is counted in.
    touches: Cell<u64>,
    timed: Cell<u64>,
    /// Timed ops started at their immediately preceding sibling's end.
    shared: Cell<u64>,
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
    open: Vec<Open>,
    paused: Option<u64>,
    faults: Faults,
    busy: u32,
    touches: u64,
    timed: u64,
    shared: u64,
}

impl Held {
    /// An empty one, its tally allocated in full.
    pub(crate) fn new() -> Self {
        Self {
            tally: Tally::new(),
            open: Vec::with_capacity(MAX_DEPTH),
            paused: None,
            faults: Faults::default(),
            busy: 0,
            touches: 0,
            timed: 0,
            shared: 0,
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
        self.shared = 0;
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
    shared: bool,
}

/// A consumed span's end. Only its caller, while dispatching consecutive
/// siblings, can hand this timestamp to another span. There is no cached
/// thread-wide timestamp to survive a gap, window switch or unwind.
pub(crate) struct Boundary(u64);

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

impl Profiler {
    /// A profiler on the real clock.
    pub(crate) fn new() -> Self {
        Self::with_clock(crate::clock::ticks)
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
            now: Cell::new(now),
            scripted: Cell::new(false),
            busy: Cell::new(0),
            touches: Cell::new(0),
            timed: Cell::new(0),
            shared: Cell::new(0),
            epochs: Cell::new(0),
        }
    }

    /// The clock spans read, now, in native ticks (what a window's UI time
    /// is measured on, D334).
    pub(crate) fn now(&self) -> u64 {
        self.now.get()()
    }

    /// The clock [`Self::now`] reads: what a layout pass carries to its
    /// pool threads, so every time of a record is on one clock.
    pub(crate) fn clock(&self) -> fn() -> u64 {
        self.now.get()
    }

    /// Whether [`Self::now`] is a test's scripted clock.
    pub(crate) fn scripted(&self) -> bool {
        self.scripted.get()
    }

    /// Read `now` from here on (a test's own clock, set on a thread's
    /// profile: spans it times last as long as the test says); `None`, the
    /// real clock again.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn set_clock(&self, now: Option<fn() -> u64>) {
        self.now.set(now.unwrap_or(crate::clock::ticks));
        self.scripted.set(now.is_some());
    }

    /// The next tally epoch ([`Self::epochs`]).
    fn next_epoch(&self) -> u32 {
        let e = self.epochs.get().wrapping_add(1);
        self.epochs.set(e);
        e
    }

    /// Swap the frame's tally and counts with `held`'s: what is charged
    /// from now on is `held`'s. Suspended spans resume on their own window's
    /// active time, excluding intervening turns on this thread.
    /// `false`, nothing swapped, while a view holds the tally.
    pub(crate) fn swap(&self, held: &mut Held) -> bool {
        let Ok(mut tally) = self.tally.try_borrow_mut() else {
            self.busy();
            return false;
        };
        let Ok(mut stack) = self.stack.try_borrow_mut() else {
            self.busy();
            return false;
        };
        if !stack.open.is_empty() || held.paused.is_some() {
            let now = self.now.get()();
            if let Some(start) = held.paused {
                let away = now.saturating_sub(start);
                for span in &mut held.open {
                    span.start = span.start.saturating_add(away);
                }
            }
            held.paused = (!stack.open.is_empty()).then_some(now);
        }
        std::mem::swap(&mut stack.open, &mut held.open);
        std::mem::swap(&mut stack.faults, &mut held.faults);
        held.busy = self.busy.replace(held.busy);
        std::mem::swap(&mut *tally, &mut held.tally);
        tally.set_epoch(self.next_epoch());
        held.touches = self.touches.replace(held.touches);
        held.timed = self.timed.replace(held.timed);
        held.shared = self.shared.replace(held.shared);
        true
    }

    /// Fold `held` into the frame's tally and counts, and empty it.
    pub(crate) fn absorb(&self, held: &mut Held) {
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                tally.absorb(&held.tally);
                self.touches.set(self.touches.get().saturating_add(held.touches));
                self.timed.set(self.timed.get().saturating_add(held.timed));
                self.shared.set(self.shared.get().saturating_add(held.shared));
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
        self.open_after(key, None)
    }

    pub(crate) fn open_after(&self, key: Key, boundary: Option<Boundary>) -> Token {
        if !key.op.timed() {
            return Token::counted(key);
        }
        let shared = boundary.is_some();
        self.enter(key, boundary.map_or_else(self.now.get(), |b| b.0), shared)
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

    /// Charge one timed op its owner timed itself (a layout op recorded
    /// where it ran, on whatever thread, and charged here after): raw self
    /// time, its outcome. Counted as a span pair is (one timed op, two
    /// touches: its record and its charge), so D308's added time reads it
    /// as it reads a span.
    pub(crate) fn charge_timed(&self, key: Key, ticks: u64, unchanged: bool, flags: u16) {
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                self.touched();
                self.touched();
                self.timed.set(self.timed.get().saturating_add(1));
                tally.charge(key, flags, 1, u32::from(unchanged), Some(ticks));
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

    pub(crate) fn shared(&self) -> u64 {
        self.shared.get()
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
        self.shared.set(0);
        match self.tally.try_borrow_mut() {
            Ok(mut tally) => {
                tally.reset();
                tally.set_epoch(self.next_epoch());
            }
            Err(_) => self.busy(),
        }
    }

    fn enter(&self, key: Key, start: u64, shared: bool) -> Token {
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
            shared,
        }
    }

    /// Charge the span once and return the boundary if it was timed.
    pub(crate) fn close(&self, span: &Token) -> Option<Boundary> {
        if span.depth == 0 {
            // Counted only: not timed, past the depth, or refused at entry.
            self.count(span.key, span.flags, 1, u32::from(span.unchanged));
            return None;
        }
        let end = self.now.get()();
        let Some((open, own)) = self.pop(span, end) else {
            // Already discarded by an out-of-order exit below it: counted, untimed.
            self.count(span.key, span.flags, 1, u32::from(span.unchanged));
            return None;
        };
        let Ok(mut tally) = self.tally.try_borrow_mut() else {
            self.busy();
            return None;
        };
        let entry = match open.entry {
            Some(at) if open.epoch == tally.epoch() => at,
            _ => tally.touch(open.key),
        };
        self.touched();
        self.timed.set(self.timed.get().saturating_add(1));
        if span.shared {
            self.shared.set(self.shared.get().saturating_add(1));
        }
        tally.charge_at(entry, span.flags, 1, u32::from(span.unchanged), Some(own));
        Some(Boundary(end))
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
            shared: false,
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
        self.profiler.close(&self.token);
    }
}

/// Ops a span times are a subset of [`OPS`].
const _: () = assert!(OPS.len() <= 64 && MAX_DEPTH < 255);

#[cfg(test)]
pub(super) fn timed_ops() -> usize {
    OPS.iter().filter(|op| op.timed()).count()
}

#[test]
fn nested_window_suspends_its_open_spans() {
    use super::{Cause, Op, Phase, Site};
    use std::sync::atomic::{AtomicU64, Ordering};
    static AT: AtomicU64 = AtomicU64::new(0);
    let p = Profiler::with_clock(|| AT.load(Ordering::Relaxed));
    let key = Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Layout, Op::Binding);
    let guard = p.open(key);
    let mut other = Held::new();
    AT.store(5, Ordering::Relaxed);
    assert!(p.swap(&mut other));
    assert_eq!(p.depth(), 0);
    AT.store(105, Ordering::Relaxed);
    assert!(p.swap(&mut other));
    assert_eq!(p.depth(), 1);
    AT.store(110, Ordering::Relaxed);
    p.close(&guard);
    assert_eq!(p.entries().unwrap()[0].self_ns, 10);
}

#[cfg(test)]
#[test]
fn shared_sibling_boundary_conserves_nested_self_and_worst_times() {
    use super::{Cause, Op, Phase, Site};
    // A read advances by 10 ns, so an extra read changes both the total
    // and which site was charged. The two siblings deliberately share a key.
    static READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    fn clock() -> u64 {
        READS.fetch_add(10, std::sync::atomic::Ordering::Relaxed)
    }
    let p = Profiler::with_clock(clock);
    let key = |op| Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Build, op);
    let parent = p.open(key(Op::Body));
    let first = p.open(key(Op::Binding));
    let nested = p.open(key(Op::Shape));
    p.close(&nested);
    let boundary = p.close(&first);
    let second = p.open_after(key(Op::Binding), boundary);
    p.close(&second);
    p.close(&parent);
    let entries = p.entries().unwrap();
    let times = |op| {
        let e = entries.iter().find(|e| e.key == key(op)).unwrap();
        (e.self_ns, e.max_ns)
    };
    assert_eq!(times(Op::Body), (20, 20));
    assert_eq!(times(Op::Binding), (30, 20));
    assert_eq!(times(Op::Shape), (10, 10));
    assert_eq!(entries.iter().map(|e| e.self_ns).sum::<u64>(), 60);
    assert_eq!(READS.load(std::sync::atomic::Ordering::Relaxed), 70);
    assert_eq!((p.timed(), p.shared()), (4, 1));
}
