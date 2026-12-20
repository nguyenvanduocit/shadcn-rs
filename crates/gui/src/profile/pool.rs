//! The record pool (ADR-0051 §4, D300): [`POOL_BLOCKS`] blocks of
//! [`BLOCK_BYTES`], made once by [`pool`] and passed between the UI thread
//! and one consumer (gui-telemetry's worker) through two bounded channels.
//!
//! The UI thread takes a free block, writes a frame's [`FrameRecord`] and
//! attribution block into it and hands it on; the consumer reads it and
//! gives it back. Neither step allocates or blocks on the UI thread: a
//! bounded channel's `try_send` and `try_recv` are a few atomic steps, and
//! a waker is touched only when the consumer parks, which it never does on
//! the channels themselves (it parks on its own thread, [`Feed::wait`]).
//! When no block is free the frame's block is dropped and counted
//! ([`Feed::dropped`]), never waited for.
//!
//! The consumer is woken at most once per [`WAKE_EVERY_NS`] of frames, or
//! when [`WAKE_PENDING`] blocks wait, and never while no frame runs: no
//! timer (D300's idle and active wakeup budgets).
//!
//! Interner deltas (§4.4) travel on a third, unbounded channel: a name is
//! sent once, when it is first interned (a mount, the one moment D300
//! allows an allocation), so a frame that interns nothing sends nothing.

use std::panic::Location;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};

use super::record::{
    BLOCK_BYTES, BLOCK_ENTRY_BYTES, BLOCK_HEADER_BYTES, BlockScratch, FRAME_RECORD_BYTES, FrameRecord, encode_block,
};
use super::site::{Name, Names, PageName, Pages, SiteName, Sites};
use super::tally::Entry;
use super::{Handled, Shows};
use crate::compositor::present::{PresentFeed, PresentSink, PresentVisitor, present_channel};

/// The blocks a pool holds (§4: 64 × 8 KB).
pub(crate) const POOL_BLOCKS: usize = 64;
/// Blocks waiting that wake the consumer, whatever the time since the last wake.
pub(crate) const WAKE_PENDING: usize = 48;
/// Frame time between wakes while frames flow: at most 4 a second (D300).
pub(crate) const WAKE_EVERY_NS: u64 = 250_000_000;

type Buf = Box<[u8]>;

/// What both sides read: counted; the UI side never waits on a lock.
///
/// The wake rule (D311). The UI side sets `woken`, then only tries the
/// `waiter` lock; when the try fails it unparks no one, and the holder of
/// the lock covers for it. Only a holder that reads `woken` after its own
/// critical section may cover, and there are two:
/// - [`Feed::wait`] registers under the lock, then reads `woken`: a wake
///   stored meanwhile is seen before it parks.
/// - [`FeedWaker::wake`] clones the waiter under the lock, lets the lock go,
///   then unparks. A UI store that met the held lock happened before that
///   release, so the unpark comes after the store, and the park it ends
///   returns to read `woken` set. Unparking while still holding the lock
///   breaks this: the waiter can spend that token and park again before
///   the UI's store, and the UI's failed try then wakes no one.
///
/// Nothing calls out to other code while it holds `waiter`: formatting
/// included, so [`Debug`](std::fmt::Debug) reads the atomics only.
#[derive(Default)]
struct Shared {
    /// Frames whose block was dropped: no block free, or the consumer gone.
    dropped: AtomicU64,
    /// Wakes the UI side found due: each counted, whether or not the
    /// consumer took the last one yet (what D300's wakeup budget counts).
    wakes: AtomicU64,
    /// Blocks handed on and not yet drained.
    pending: AtomicUsize,
    /// A wake not yet taken by [`Feed::wait`].
    woken: AtomicBool,
    /// The UI side is gone: nothing more will come.
    closed: AtomicBool,
    /// The [`Feed`] is dropped: a [`FeedWaker`] wakes nothing.
    feed_gone: AtomicBool,
    /// The thread that waits ([`Feed::wait`]): the last to wait, so a feed
    /// handed to a new consumer thread is woken there.
    waiter: Mutex<Option<std::thread::Thread>>,
    /// Testing: the UI side's tries of `waiter` ([`Feed::lock_tries`]).
    #[cfg(any(test, feature = "testing"))]
    ui_lock_tries: AtomicU64,
    /// Tests: a hook [`FeedWaker::wake`] calls at its steps, to force a schedule.
    #[cfg(test)]
    pause: Mutex<PauseHook>,
    /// Tests: how many times [`Feed::wait`] went to park.
    #[cfg(test)]
    parks: AtomicUsize,
}

/// A step of [`FeedWaker::wake`] a test can hold it at.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pause {
    /// The latch is set; the waiter is not read yet.
    Stored,
    /// The waiter was unparked; `wake` returns next.
    Unparked,
}

#[cfg(test)]
#[derive(Default)]
struct PauseHook(Option<Box<dyn FnMut(Pause) + Send>>);

#[cfg(test)]
impl std::fmt::Debug for PauseHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PauseHook")
    }
}

/// The atomics only: never the `waiter` lock, so a formatter that wakes the
/// feed cannot deadlock on it or poison it.
impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("dropped", &self.dropped.load(Ordering::Relaxed))
            .field("wakes", &self.wakes.load(Ordering::Relaxed))
            .field("pending", &self.pending.load(Ordering::Relaxed))
            .field("woken", &self.woken.load(Ordering::Relaxed))
            .field("closed", &self.closed.load(Ordering::Relaxed))
            .field("feed_gone", &self.feed_gone.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl Shared {
    #[cfg(test)]
    fn pause_at(&self, at: Pause) {
        if let Ok(mut hook) = self.pause.lock()
            && let Some(hook) = hook.0.as_mut()
        {
            hook(at);
        }
    }

    fn wake(&self) {
        self.wakes.fetch_add(1, Ordering::Relaxed);
        if !self.woken.swap(true, Ordering::AcqRel) {
            #[cfg(any(test, feature = "testing"))]
            self.ui_lock_tries.fetch_add(1, Ordering::Relaxed);
            // The UI side only tries the lock: whoever holds it reads `woken`
            // after it lets go, so it misses no wake (the rule above). A
            // poisoned lock still holds the waiter: unpark it.
            self.unpark_waiter();
        }
    }

    /// A competing producer releases the lock before it unparks. A registering
    /// consumer releases it before checking the latch. Either covers a failed try.
    fn unpark_waiter(&self) {
        let waiter = match self.waiter.try_lock() {
            Ok(waiter) => waiter.clone(),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner().clone(),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(t) = waiter {
            t.unpark();
        }
    }
}

/// How far each interner's delta was sent.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sent {
    sites: usize,
    names: usize,
    pages: usize,
    /// The wall anchor last sent ([`NameDelta::Wall`]).
    wall: Option<(u64, u64)>,
}

/// The UI thread's side of a pool, attached by [`Sink::attach`].
#[derive(Debug)]
pub(crate) struct Out {
    free: Receiver<Buf>,
    filled: SyncSender<Buf>,
    names: Sender<NameDelta>,
    /// The present records' side, for the render thread of the window
    /// this UI thread draws ([`crate::compositor::present::serve`]).
    presents: Option<PresentSink>,
    shared: Arc<Shared>,
    /// The frame time of the last wake; `None` before the first.
    woke_at: Option<u64>,
    sent: Sent,
    /// The last window number this session gave (issue 927): a record's
    /// `window` is `u16`, while an engine window id is any `u64` (a thread
    /// leases them in blocks of 2^16), so each window the session sees gets
    /// the next number from 1, kept with the window's own profile state
    /// while it lives (`wire::Field::window_number`). 0 is no window (a
    /// thread's own turn). A number is never given twice in a session: past
    /// `u16::MAX - 1` windows every later one is `u16::MAX`, flagged
    /// saturated.
    last_window: u16,
}

impl Drop for Out {
    fn drop(&mut self) {
        drop(self.presents.take());
        self.shared.closed.store(true, Ordering::SeqCst);
        self.shared.woken.store(false, Ordering::Release);
        self.shared.wake();
    }
}

type FrameVisitor<'a> = dyn FnMut(&[u8], &Handled<'_>) + 'a;
pub(super) const HANDLED_MAX: usize = 128;
const HANDLED_START: usize = BLOCK_BYTES - (4 + 4 * HANDLED_MAX);
const _: () = assert!(
    FRAME_RECORD_BYTES + BLOCK_HEADER_BYTES + super::record::BLOCK_ENTRIES * BLOCK_ENTRY_BYTES <= HANDLED_START
);
impl Out {
    /// The next window number of the session ([`Out::last_window`]): a
    /// counter, nothing kept here.
    pub(crate) fn next_window(&mut self) -> u16 {
        self.last_window = self.last_window.saturating_add(1);
        self.last_window
    }

    /// Write a frame's record and attribution into a free block and hand
    /// it on; counted as dropped when no block is free. `at` is the frame's
    /// time, for the wake rule. Whether the consumer is still there.
    pub(crate) fn write(
        &mut self,
        record: &FrameRecord,
        entries: &[Entry],
        scratch: &mut BlockScratch,
        handled: &Handled<'_>,
        at: u64,
    ) -> bool {
        // Before the block: the consumer dates it by the anchor in effect.
        self.send_wall();
        let mut buf = match self.free.try_recv() {
            Ok(buf) => buf,
            Err(TryRecvError::Empty) => {
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                self.wake_if(at, true);
                return true;
            }
            Err(TryRecvError::Disconnected) => {
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                return false;
            }
        };
        if let Some((header, tail)) = buf
            .get_mut(HANDLED_START..)
            .and_then(<[u8]>::split_first_chunk_mut::<4>)
        {
            let [lo, hi] = u16::try_from(handled.seqs.len()).unwrap_or(u16::MAX).to_le_bytes();
            *header = [lo, hi, u8::from(handled.truncated), 0];
            for (raw, seq) in tail.as_chunks_mut::<4>().0.iter_mut().zip(handled.seqs) {
                *raw = seq.to_le_bytes();
            }
        }
        let (head, rest) = buf.split_at_mut(FRAME_RECORD_BYTES.min(BLOCK_BYTES));
        if let Ok(head) = <&mut [u8; FRAME_RECORD_BYTES]>::try_from(head) {
            record.encode(head);
        }
        // A block always fits: the record and the largest attribution block
        // are checked at compile time to fit in one (`record.rs`).
        if encode_block(entries, scratch, rest).is_none() {
            // Unreachable; if not, the record goes without its attribution
            // (an empty block always fits) and the block stays in the pool.
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
            encode_block(&[], scratch, rest);
        }
        // Counted before it is sent, so the consumer never takes it first.
        let pending = self.shared.pending.fetch_add(1, Ordering::AcqRel).saturating_add(1);
        match self.filled.try_send(buf) {
            Ok(()) => {
                // An idle frame's record (no cause, no op) wakes no one
                // until the pool fills (D300: no wakeup while idle).
                let full = pending >= WAKE_PENDING;
                if full || record.cause_bits != 0 || !entries.is_empty() {
                    self.wake_if(at, full);
                }
                true
            }
            Err(TrySendError::Full(_)) => {
                // Unreachable: the channel holds every block of the pool.
                self.shared.pending.fetch_sub(1, Ordering::AcqRel);
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                true
            }
            Err(TrySendError::Disconnected(_)) => {
                self.shared.pending.fetch_sub(1, Ordering::AcqRel);
                self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    fn wake_if(&mut self, at: u64, full: bool) {
        let due = self.woke_at.is_none_or(|w| at.saturating_sub(w) >= WAKE_EVERY_NS);
        if full || due {
            self.woke_at = Some(at);
            self.shared.wake();
        }
    }

    /// Send the wall anchor when it changed since the last call
    /// ([`NameDelta::Wall`]): a steady frame compares two numbers and sends
    /// nothing, and the send wakes no one.
    pub(crate) fn send_wall(&mut self) {
        let anchor = crate::clock::wall_anchor();
        if self.sent.wall != Some(anchor) {
            self.sent.wall = Some(anchor);
            let (from_ns, epoch_ms) = anchor;
            // A consumer gone takes no anchor: nothing to keep.
            self.names.send(NameDelta::Wall { from_ns, epoch_ms }).ok();
        }
    }

    /// Send what the interners added since the last call (§4.4), the wall
    /// anchor first.
    pub(crate) fn send_names(&mut self, sites: &Sites, names: &Names, pages: &Pages) {
        self.send_wall();
        if sites.len() > self.sent.sites {
            for (id, parent, name) in sites.since(self.sent.sites) {
                // A consumer gone takes no names: nothing to keep.
                self.names
                    .send(NameDelta::Site {
                        id: id.raw(),
                        parent: parent.raw(),
                        name,
                    })
                    .ok();
            }
            self.sent.sites = sites.len();
        }
        if names.len() > self.sent.names {
            for (id, name) in names.since(self.sent.names) {
                let name = match name {
                    Name::Label(label) => SignalName::Label(label),
                    Name::At(at) => SignalName::At(at),
                };
                self.names.send(NameDelta::Signal { id: id.raw(), name }).ok();
            }
            self.sent.names = names.len();
        }
        if pages.len() > self.sent.pages {
            for (id, page) in pages.since(self.sent.pages) {
                let name = match page {
                    PageName::Site(site) => PageLabel::Site(site.raw()),
                    PageName::Named(name) => PageLabel::Named(name),
                };
                self.names.send(NameDelta::Page { id: id.raw(), name }).ok();
            }
            self.sent.pages = pages.len();
        }
    }
}

/// The UI side of a pool ([`pool`]), for the UI thread to attach
/// ([`Sink::attach`], or `RunOptions::profile`). A clone is the same sink:
/// the first attach takes it.
#[derive(Clone)]
pub struct Sink(Arc<Mutex<Option<Out>>>);

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sink")
    }
}

/// Equal when they are clones of one sink.
impl PartialEq for Sink {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Sink {}

impl Sink {
    /// Write this thread's frames into the pool from now on: the thread
    /// that draws them (the UI thread) attaches it. What the interners
    /// hold so far is sent first. Taken once: a later attach of a clone,
    /// or on another thread, does nothing. In a check it does nothing:
    /// taking the `Out` there would empty the live sink into the check's
    /// throwaway profile state.
    pub fn attach(self) {
        if crate::engine::forking() {
            return;
        }
        let out = self.0.lock().ok().and_then(|mut o| o.take());
        if let Some(mut out) = out {
            // The render thread of the window this thread draws writes its
            // present records into the same pool (§4.3).
            if let Some(sink) = out.presents.take() {
                crate::compositor::present::attach(sink);
            }
            super::wire::attach(out);
        }
    }
}

/// The consumer's side of a pool ([`pool`]): blocks to read, interner
/// deltas, and the counts D300 judges. Read it off the UI thread.
pub struct Feed {
    filled: Receiver<Buf>,
    free: SyncSender<Buf>,
    names: Receiver<NameDelta>,
    presents: PresentFeed,
    shared: Arc<Shared>,
}

/// The counts only: never the waiter lock (see `Shared`).
impl std::fmt::Debug for Feed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Feed")
            .field("shared", &*self.shared)
            .finish_non_exhaustive()
    }
}

/// A pool of 64 blocks of 8 KB: the UI side to attach and the
/// consumer's side. Every block is allocated here, never on the UI thread.
#[must_use]
pub fn pool() -> (Sink, Feed) {
    let (free_tx, free_rx) = std::sync::mpsc::sync_channel::<Buf>(POOL_BLOCKS);
    let (filled_tx, filled_rx) = std::sync::mpsc::sync_channel::<Buf>(POOL_BLOCKS);
    let (names_tx, names_rx) = std::sync::mpsc::channel();
    for _ in 0..POOL_BLOCKS {
        drop(free_tx.try_send(vec![0u8; BLOCK_BYTES].into_boxed_slice()));
    }
    let shared = Arc::new(Shared::default());
    let waker = Arc::clone(&shared);
    let (presents_tx, presents_rx) = present_channel(Arc::new(move |closing| {
        if !closing || waker.closed.load(Ordering::SeqCst) {
            waker.wake();
        }
    }));
    let out = Out {
        free: free_rx,
        filled: filled_tx,
        names: names_tx,
        presents: Some(presents_tx),
        shared: Arc::clone(&shared),
        woke_at: None,
        sent: Sent::default(),
        last_window: 0,
    };
    (
        Sink(Arc::new(Mutex::new(Some(out)))),
        Feed {
            filled: filled_rx,
            free: free_tx,
            names: names_rx,
            presents: presents_rx,
            shared,
        },
    )
}

impl Feed {
    /// Call `f` with each filled block, oldest first, then give it back to
    /// the pool; how many. A block is a frame's 384-byte `FrameRecord`
    /// followed by its attribution block (ADR-0051 §4.1, §4.2; the layouts
    /// are in `tools/fixtures/field/README.md`). The second argument borrows the
    /// exact UI input IDs from this window. Only the first argument is forwarded
    /// on the wire. Never blocks.
    pub fn drain(&mut self, mut f: impl FnMut(&[u8], &Handled<'_>)) -> usize {
        let f: &mut FrameVisitor<'_> = &mut f;
        self.drain_dyn(f)
    }

    fn drain_dyn(&mut self, f: &mut FrameVisitor<'_>) -> usize {
        let mut n = 0usize;
        while let Ok(buf) = self.filled.try_recv() {
            self.shared.pending.fetch_sub(1, Ordering::AcqRel);
            // Given back however `f` ends, a panic included (class 1).
            let lent = Lent {
                buf: Some(buf),
                free: &self.free,
            };
            if let Some(buf) = &lent.buf {
                let mut seqs = [0; HANDLED_MAX];
                if let Some(([lo, hi, flags, _], tail)) =
                    buf.get(HANDLED_START..).and_then(<[u8]>::split_first_chunk::<4>)
                {
                    let count = usize::from(u16::from_le_bytes([*lo, *hi])).min(HANDLED_MAX);
                    for (slot, raw) in seqs.iter_mut().take(count).zip(tail.as_chunks::<4>().0) {
                        *slot = u32::from_le_bytes(*raw);
                    }
                    f(
                        block_bytes(buf),
                        &Handled::new(seqs.get(..count).unwrap_or_default(), flags & 1 != 0),
                    );
                }
            }
            n = n.saturating_add(1);
            drop(lent);
        }
        n
    }

    /// Drain completed gestures for which window close left no present.
    pub fn gestures(&mut self, mut f: impl FnMut(&crate::observe::ScrollGesture)) {
        let visitor: &mut dyn FnMut(&crate::observe::ScrollGesture) = &mut f;
        self.presents.gestures(visitor);
    }

    /// Drain this window's presents in draw order. Each callback receives the
    /// 64-byte v2 record, its exact input members, the draw interval and any
    /// completed gesture (D316/D319). A failed draw has zero members.
    pub fn presents(&mut self, mut f: impl FnMut(&[u8], &Shows<'_>)) -> usize {
        let visitor: &mut PresentVisitor<'_> = &mut f;
        self.presents.drain(visitor)
    }

    /// Presents whose requested GPU timestamps were lost before delivery.
    #[must_use]
    pub fn gpu_times_lost(&self) -> u64 {
        self.presents.gpu_times_lost()
    }

    /// Whole presents lost to bounded storage, exhausted IDs or a disconnected reader.
    #[must_use]
    pub fn presents_dropped(&self) -> u64 {
        self.presents.dropped()
    }

    /// Call `f` with each interner entry made since the last call (§4.4):
    /// sites, signal names and pages, each once. Drain the blocks first:
    /// every name a drained block holds was sent before it.
    pub fn names(&mut self, mut f: impl FnMut(NameDelta)) -> usize {
        let f: &mut dyn FnMut(NameDelta) = &mut f;
        self.names_dyn(f)
    }

    fn names_dyn(&mut self, f: &mut dyn FnMut(NameDelta)) -> usize {
        let mut n = 0usize;
        while let Ok(delta) = self.names.try_recv() {
            f(delta);
            n = n.saturating_add(1);
        }
        n
    }

    /// Wait, with no timer, until this consumer is woken: `true` when the
    /// UI side woke it (blocks are waiting, or it just went: drain them) or
    /// a [`FeedWaker`] did (drain, then serve what it woke for). `false`
    /// when the UI side is gone and no wake is pending: no more blocks come.
    /// That is not final for the waker: a [`FeedWaker::wake`] after it makes
    /// the next call return `true` once (a stop still to serve). The thread
    /// that calls it is the one woken, whichever thread waited before (a
    /// feed handed to a restarted worker waits there).
    pub fn wait(&self) -> bool {
        self.wait_for(None)
    }

    /// [`Self::wait`], parking at most once for at most `timeout`: `true`
    /// only when it took a wake (UI side or [`FeedWaker`]), `false` when the
    /// timeout passed, the park returned early with no wake, or the UI side
    /// is gone with no wake pending ([`Self::is_closed`] tells). gui reads no
    /// clock: a caller with a deadline keeps it and passes what is left
    /// (D313). A wake that comes after it gave up stays for the next wait.
    pub fn wait_timeout(&self, timeout: std::time::Duration) -> bool {
        self.wait_for(Some(timeout))
    }

    /// Register this thread, then read the latch (the rule on `Shared`):
    /// park until woken, or once for `timeout`.
    fn wait_for(&self, timeout: Option<std::time::Duration>) -> bool {
        let me = std::thread::current();
        match self.shared.waiter.lock() {
            Ok(mut w) => *w = Some(me),
            Err(poisoned) => *poisoned.into_inner() = Some(me),
        }
        loop {
            if self.shared.woken.swap(false, Ordering::AcqRel) {
                return true;
            }
            if self.is_closed() {
                return false;
            }
            #[cfg(test)]
            self.shared.parks.fetch_add(1, Ordering::SeqCst);
            let Some(timeout) = timeout else {
                std::thread::park();
                continue;
            };
            std::thread::park_timeout(timeout);
            // One park: whatever ended it, only a wake taken now is `true`.
            // A wake after this swap stays latched for the next wait.
            return self.shared.woken.swap(false, Ordering::AcqRel);
        }
    }

    /// A handle that wakes this feed's consumer from another thread
    /// ([`FeedWaker::wake`]).
    #[must_use]
    pub fn waker(&self) -> FeedWaker {
        FeedWaker(Arc::clone(&self.shared))
    }

    /// Frames whose block was dropped: no block was free (the consumer
    /// fell behind), or it was gone. D300: 0.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Wakes the UI side found due, each counted whether or not this
    /// consumer had taken the one before ([`Self::wait`]).
    #[must_use]
    pub fn wakes(&self) -> u64 {
        self.shared.wakes.load(Ordering::Relaxed)
    }

    /// Times the UI side tried the `waiter` lock: a wake that found the
    /// latch clear ([`Self::wakes`] counts every wake, this only those that
    /// reach the lock). For FIELD-OBS-MEASURE (D300: 0 locks per frame).
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    #[must_use]
    pub fn lock_tries(&self) -> u64 {
        self.shared.ui_lock_tries.load(Ordering::Relaxed)
    }

    /// Blocks filled and not yet drained.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.shared.pending.load(Ordering::Acquire)
    }

    /// Both producers have closed. A final drain of frames and presents takes the tail.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::SeqCst) && self.presents.closed()
    }
}

/// Wakes a [`Feed`]'s consumer from another thread of its own (a stop, an
/// app event its thread also serves), so one thread can wait on the feed
/// and its other inputs ([`Feed::waker`]).
#[derive(Clone)]
pub struct FeedWaker(Arc<Shared>);

impl std::fmt::Debug for FeedWaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FeedWaker")
    }
}

impl FeedWaker {
    /// Wake the consumer: its [`Feed::wait`] returns `true`, now or at its
    /// next call. Not a UI wake: [`Feed::wakes`] does not count it. After
    /// the feed is dropped it does nothing, except that a wake racing the
    /// drop (past the check of `feed_gone` before the drop marks it) may
    /// unpark the thread that last waited once more: a spurious unpark,
    /// which [`std::thread::park`]'s contract allows every parked thread.
    pub fn wake(&self) {
        let shared = &*self.0;
        if shared.feed_gone.load(Ordering::Acquire) {
            return;
        }
        // Claim the latch with the same ordering as a UI wake. The first
        // producer unparks; a registering consumer checks it before parking.
        if shared.woken.swap(true, Ordering::AcqRel) {
            return;
        }
        #[cfg(test)]
        shared.pause_at(Pause::Stored);
        shared.unpark_waiter();
        #[cfg(test)]
        shared.pause_at(Pause::Unparked);
    }
}

/// Dropped, its consumer is gone: a [`FeedWaker`] left behind wakes
/// nothing (the thread that waited may wait on something else now).
impl Drop for Feed {
    fn drop(&mut self) {
        self.shared.feed_gone.store(true, Ordering::Release);
    }
}

/// A block a reader holds: back in the pool's free queue when it drops,
/// on return or unwind, so a reader that panics loses no block. The UI
/// side may be gone; then the block goes with this one.
struct Lent<'a> {
    buf: Option<Buf>,
    free: &'a SyncSender<Buf>,
}

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        if let Some(buf) = self.buf.take() {
            drop(self.free.try_send(buf));
        }
    }
}

/// A block's bytes: the record and its attribution block, as long as the
/// header says (the rest of the block is unused).
fn block_bytes(buf: &[u8]) -> &[u8] {
    let entries = buf
        .get(FRAME_RECORD_BYTES.saturating_add(2)..FRAME_RECORD_BYTES.saturating_add(4))
        .and_then(|b| <[u8; 2]>::try_from(b).ok())
        .map_or(0, |b| usize::from(u16::from_le_bytes(b)));
    let len = FRAME_RECORD_BYTES
        .saturating_add(BLOCK_HEADER_BYTES)
        .saturating_add(entries.saturating_mul(BLOCK_ENTRY_BYTES));
    buf.get(..len).unwrap_or(buf)
}

/// One interner entry (ADR-0051 §4.4): what a site, signal or page id
/// names. Every name is static: no user content leaves (§2.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NameDelta {
    /// A component path's last segment under its parent (site 0 is the root).
    Site {
        /// The site.
        id: u32,
        /// Its parent's site.
        parent: u32,
        /// What it is: a component body, an engine site, `<other>` or `…`
        /// (a fold). Key a path on its codes ([`SiteName::code`]); show it
        /// by [`SiteName::name`] (D392, D393).
        name: SiteName,
    },
    /// A signal's name (the id of a `Signal` cause).
    Signal {
        /// The name id.
        id: u32,
        /// Its label, else where it was made.
        name: SignalName,
    },
    /// A page (`0` is no page, `0xFFFF` `<other>`).
    Page {
        /// The page id.
        id: u16,
        /// What names it.
        name: PageLabel,
    },
    /// Not a name: the wall clock's anchor, which dates the session's times
    /// (`*_ns`). Sent first and again only when the UI thread takes the wall
    /// epoch again (a system sleep or a time sync, seen at a frame
    /// boundary): a time at or past `from_ns` is `epoch_ms + ns / 1e6` ms
    /// since the Unix epoch. Like the names, it comes before the blocks
    /// that need it.
    Wall {
        /// The session time (ns) from which it holds: one past the last
        /// frame before the jump.
        from_ns: u64,
        /// The wall time at the session clock's zero, ms since the Unix epoch.
        epoch_ms: u64,
    },
}

/// What a signal goes by: its label, else its creation site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignalName {
    /// The label it was given ([`crate::Signal::labeled`]).
    Label(&'static str),
    /// Where it was made.
    At(&'static Location<'static>),
}

/// What names a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PageLabel {
    /// The active panel's site (automatic pages).
    Site(u32),
    /// A name the app set ([`super::page`]).
    Named(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;
    use std::sync::mpsc;
    use std::time::Duration;

    /// D311: a wake after its feed is dropped is a no-op: no latch set, no
    /// waiter (a thread that may now wait on something else) unparked.
    #[test]
    fn a_wake_after_the_feed_is_dropped_does_nothing() {
        let (_sink, feed) = pool();
        let waker = feed.waker();
        let shared = Arc::clone(&waker.0);
        // A waiter registered once, as `Feed::wait` leaves it.
        if let Ok(mut w) = shared.waiter.lock() {
            *w = Some(std::thread::current());
        }
        drop(feed);
        waker.wake();
        assert!(
            !shared.woken.load(Ordering::Acquire),
            "the dropped feed's latch stays unset"
        );
        assert_eq!(shared.wakes.load(Ordering::Relaxed), 0);
    }

    const PATIENCE: Duration = Duration::from_secs(10);

    /// Whether the consumer went to park `n` times within [`PATIENCE`].
    fn parked(shared: &Shared, n: usize) -> bool {
        let since = std::time::Instant::now();
        while shared.parks.load(Ordering::SeqCst) < n {
            if since.elapsed() > PATIENCE {
                return false;
            }
            std::thread::yield_now();
        }
        true
    }

    /// D311 review A: a consumer wake must not hold the waiter lock while it
    /// unparks. Forced schedule: the waker K sets the latch; the consumer W
    /// takes it, waits again and parks; K unparks W (a token W spends, then
    /// parks again) and is held there; the UI wakes. Had K kept the lock,
    /// the UI's `try_lock` fails, it unparks no one, and W sleeps with the
    /// latch set until some later consumer wake.
    #[test]
    fn a_consumer_wake_never_hides_a_ui_wake_behind_its_lock() {
        let (_sink, feed) = pool();
        let shared = Arc::clone(&feed.shared);
        let waker = feed.waker();
        let rescue = feed.waker();
        let (at_tx, at_rx) = mpsc::channel();
        let (go_tx, go_rx) = mpsc::channel::<()>();
        if let Ok(mut hook) = shared.pause.lock() {
            hook.0 = Some(Box::new(move |at| {
                at_tx.send(at).ok();
                go_rx.recv_timeout(PATIENCE).ok();
            }));
        }
        let (start_tx, start_rx) = mpsc::channel::<()>();
        let (woke_tx, woke_rx) = mpsc::channel();
        let consumer = std::thread::spawn(move || {
            start_rx.recv_timeout(PATIENCE).ok();
            woke_tx.send(feed.wait()).ok();
            woke_tx.send(feed.wait()).ok();
        });
        let k = std::thread::spawn(move || waker.wake());

        assert_eq!(at_rx.recv_timeout(PATIENCE), Ok(Pause::Stored));
        start_tx.send(()).ok();
        assert_eq!(woke_rx.recv_timeout(PATIENCE), Ok(true), "W takes K's latch");
        assert!(parked(&shared, 1), "W waits again and parks");
        go_tx.send(()).ok();
        assert_eq!(at_rx.recv_timeout(PATIENCE), Ok(Pause::Unparked));
        assert!(parked(&shared, 2), "W spent K's token and parked again");
        // The UI's wake, while K is held after its unpark.
        shared.wake();
        go_tx.send(()).ok();
        k.join().ok();
        let second = woke_rx.recv_timeout(PATIENCE);

        if let Ok(mut hook) = shared.pause.lock() {
            hook.0 = None;
        }
        rescue.wake();
        consumer.join().ok();
        assert_eq!(
            second,
            Ok(true),
            "the UI's wake was lost behind the consumer wake's lock"
        );
        assert_eq!(shared.wakes.load(Ordering::Relaxed), 1);
    }

    /// D313: with no wake, `wait_timeout` returns `false` once its timeout
    /// is spent.
    #[test]
    fn wait_timeout_returns_false_with_no_wake() {
        let (_sink, feed) = pool();
        assert!(!feed.wait_timeout(Duration::from_millis(20)));
        assert_eq!(feed.shared.parks.load(Ordering::SeqCst), 1, "it parked once");
    }

    /// D313: a consumer wake ends `wait_timeout` at once, not at its timeout.
    #[test]
    fn a_consumer_wake_ends_wait_timeout_at_once() {
        let (_sink, feed) = pool();
        let shared = Arc::clone(&feed.shared);
        let waker = feed.waker();
        let (tx, rx) = mpsc::channel();
        let consumer = std::thread::spawn(move || {
            tx.send(feed.wait_timeout(Duration::from_secs(60))).ok();
        });
        assert!(parked(&shared, 1), "the consumer parks");
        waker.wake();
        let woke = rx.recv_timeout(Duration::from_secs(2));
        if woke.is_err() {
            waker.wake();
        }
        consumer.join().ok();
        assert_eq!(woke, Ok(true), "a 60 s wait_timeout outlived the consumer wake");
    }

    /// D313: a UI wake racing the timeout is never lost: the timed call
    /// takes it, or the next `wait` returns for it. Real threads, a barrier
    /// per round, timeouts around the moment of the wake.
    #[test]
    fn a_ui_wake_racing_wait_timeout_is_never_lost() {
        race_wait(false);
    }

    #[test]
    fn field_accept_event_wakes_coalesce_until_taken() {
        let (_sink, feed) = pool();
        let (tx, rx) = mpsc::channel();
        feed.shared.pause.lock().expect("hook").0 = Some(Box::new(move |step| {
            if step == Pause::Unparked {
                tx.send(()).expect("observer");
            }
        }));
        let waker = feed.waker();
        waker.wake();
        waker.wake();
        assert_eq!(rx.try_iter().count(), 1);
        assert!(feed.wait());
        waker.wake();
        assert_eq!(rx.try_iter().count(), 1);
        assert!(feed.wait());
    }

    #[test]
    fn an_event_wake_racing_park_is_never_lost() {
        race_wait(true);
    }

    fn race_wait(event: bool) {
        const ROUNDS: u32 = 2000;
        let (_sink, feed) = pool();
        let shared = Arc::clone(&feed.shared);
        let rescue = feed.waker();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let gate = Arc::clone(&barrier);
        let (tx, rx) = mpsc::channel();
        let consumer = std::thread::spawn(move || {
            for round in 0..ROUNDS {
                gate.wait();
                let took = feed.wait_timeout(Duration::from_micros(u64::from(round % 97) * 3));
                // A wake the timed call missed stays latched for the next wait.
                let served = took || feed.wait();
                if tx.send(served).is_err() {
                    return;
                }
            }
        });
        let mut lost = None;
        for round in 0..ROUNDS {
            barrier.wait();
            // The UI's wake lands before, during or after the timed park.
            let delay = Duration::from_micros(u64::from(round % 89) * 4);
            let since = std::time::Instant::now();
            while since.elapsed() < delay {
                std::hint::spin_loop();
            }
            if event {
                rescue.wake();
            } else {
                shared.wake();
            }
            if rx.recv_timeout(PATIENCE) != Ok(true) {
                lost = Some(round);
                break;
            }
        }
        drop(rx);
        if lost.is_some() {
            rescue.wake();
        } else {
            consumer.join().ok();
        }
        assert_eq!(lost, None, "a UI wake racing wait_timeout was lost");
        assert_eq!(
            shared.wakes.load(Ordering::Relaxed),
            if event { 0 } else { u64::from(ROUNDS) }
        );
    }

    /// D313: a timeout is not a wake: `Feed::wakes` stays the UI side's count.
    #[test]
    fn a_timeout_does_not_count_as_a_wake() {
        let (_sink, feed) = pool();
        feed.wait_timeout(Duration::from_millis(5));
        feed.wait_timeout(Duration::ZERO);
        assert_eq!(feed.wakes(), 0);
        feed.waker().wake();
        assert!(feed.wait_timeout(Duration::from_secs(60)), "a consumer wake taken");
        assert_eq!(feed.wakes(), 0);
    }

    /// D311 review B: formatting a feed never takes the waiter lock, so a
    /// writer that wakes it (a diagnostic sink) cannot deadlock or poison it.
    #[test]
    fn formatting_a_feed_takes_no_lock() {
        struct DiagnosticWriter(FeedWaker);
        impl std::fmt::Write for DiagnosticWriter {
            fn write_str(&mut self, _: &str) -> std::fmt::Result {
                self.0.wake();
                Ok(())
            }
        }
        let (tx, rx) = mpsc::channel();
        // Detached: on a regression it deadlocks, and the timeout reports it.
        std::thread::spawn(move || {
            let (_sink, feed) = pool();
            let mut out = DiagnosticWriter(feed.waker());
            let written = write!(out, "{feed:?}").is_ok();
            tx.send((written, feed.wait(), feed.wakes())).ok();
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok((true, true, 0)));
    }

    /// D311 review C: a UI wake unparks the consumer through a poisoned
    /// waiter lock (a consumer thread panicked holding it).
    #[test]
    fn a_ui_wake_unparks_through_a_poisoned_lock() {
        let (_sink, feed) = pool();
        let shared = Arc::clone(&feed.shared);
        let poisoner = Arc::clone(&shared);
        let panicked = std::thread::spawn(move || {
            let _held = poisoner.waiter.lock();
            panic!("a consumer panics holding the waiter lock");
        })
        .join()
        .is_err();
        assert!(panicked && shared.waiter.is_poisoned());
        let rescue = feed.waker();
        let (tx, rx) = mpsc::channel();
        let consumer = std::thread::spawn(move || {
            tx.send(feed.wait()).ok();
        });
        assert!(parked(&shared, 1), "the consumer parks");
        shared.wake();
        let woke = rx.recv_timeout(PATIENCE);
        rescue.wake();
        consumer.join().ok();
        assert_eq!(
            woke,
            Ok(true),
            "the UI's wake did not reach a consumer behind a poisoned lock"
        );
    }

    /// SLEEP-EPOCH D1: the wall anchor goes to the consumer with the names,
    /// once when first sent and once per jump: nothing in a steady frame,
    /// and no wake of its own (the block it precedes wakes the consumer).
    #[test]
    fn the_wall_anchor_is_sent_once_per_change() {
        let (sink, mut feed) = pool();
        let mut out = sink.0.lock().unwrap().take().unwrap();
        let mut scratch = BlockScratch::new();
        let walls = |feed: &mut Feed| {
            feed.drain(|_, _| {});
            let mut got = Vec::new();
            feed.names(|delta| {
                if let NameDelta::Wall { from_ns, epoch_ms } = delta {
                    got.push((from_ns, epoch_ms));
                }
            });
            got
        };
        // Idle frames (no cause, no op): what a steady frame writes.
        write_frame(&mut out, &mut scratch);
        write_frame(&mut out, &mut scratch);
        assert_eq!(walls(&mut feed), vec![crate::clock::wall_anchor()]);
        write_frame(&mut out, &mut scratch);
        assert_eq!(walls(&mut feed), vec![], "a steady frame sends nothing");
        crate::clock::sleep_for_tests(std::time::Duration::from_secs(3600));
        write_frame(&mut out, &mut scratch);
        write_frame(&mut out, &mut scratch);
        let after = walls(&mut feed);
        assert_eq!(after, vec![crate::clock::wall_anchor()], "one delta per jump");
        assert_eq!(feed.wakes(), 0, "the anchor wakes no one");
    }

    /// Issue 1002 r2 F2 (D300, D386): the UI side tries the waiter lock only
    /// in a due wake whose latch the consumer cleared. A frame with work
    /// inside the wake interval, an idle frame, and a due wake the consumer
    /// has not taken yet try nothing.
    #[test]
    fn the_ui_side_tries_the_lock_only_in_a_due_wake() {
        let (sink, mut feed) = pool();
        let mut out = sink.0.lock().unwrap().take().unwrap();
        let mut scratch = BlockScratch::new();
        let handled = Handled::default();
        let busy = FrameRecord {
            cause_bits: 1,
            ..FrameRecord::default()
        };
        let mut write = |out: &mut Out, record: &FrameRecord, at: u64| {
            out.write(record, &[], &mut scratch, &handled, at);
        };
        write(&mut out, &busy, 1);
        assert_eq!(
            (feed.wakes(), feed.lock_tries()),
            (1, 1),
            "the first frame with work wakes"
        );
        write(&mut out, &busy, 1 + WAKE_EVERY_NS / 2);
        write(&mut out, &FrameRecord::default(), 1 + WAKE_EVERY_NS);
        assert_eq!((feed.wakes(), feed.lock_tries()), (1, 1), "not due, or idle: no try");
        write(&mut out, &busy, 1 + WAKE_EVERY_NS);
        assert_eq!(
            (feed.wakes(), feed.lock_tries()),
            (2, 1),
            "due, the last wake not taken: counted, no try"
        );
        feed.drain(|_, _| {});
        assert!(
            feed.wait_timeout(std::time::Duration::ZERO),
            "the consumer takes the wake"
        );
        write(&mut out, &busy, 1 + 2 * WAKE_EVERY_NS);
        assert_eq!((feed.wakes(), feed.lock_tries()), (3, 2), "due and taken: one try");
    }

    /// A live frame on this thread's clock, its idle record written to the
    /// pool through [`Out::write`]; its `t0_ns`.
    fn write_frame(out: &mut Out, scratch: &mut BlockScratch) -> u64 {
        crate::clock::begin_frame(0.0);
        let t0_ns = crate::clock::current_nanos();
        crate::clock::end_frame();
        let record = FrameRecord {
            t0_ns,
            ..FrameRecord::default()
        };
        let handled = Handled {
            seqs: &[],
            truncated: false,
        };
        out.write(&record, &[], scratch, &handled, t0_ns);
        t0_ns
    }

    /// SLEEP-EPOCH D1, review r1 Codex 1a (producer side): a frame written
    /// before a sleep and one written after it, both still in the pool when
    /// the consumer drains, come with the anchors that date them: the jump's
    /// delta is sent before the later block, and holds from past the
    /// earlier frame, so the earlier one keeps the anchor before the sleep.
    #[test]
    fn a_frame_queued_before_a_sleep_keeps_the_anchor_before_it() {
        let (sink, mut feed) = pool();
        let mut out = sink.0.lock().unwrap().take().unwrap();
        let mut scratch = BlockScratch::new();
        let before = write_frame(&mut out, &mut scratch);
        crate::clock::sleep_for_tests(std::time::Duration::from_secs(3600));
        let after = write_frame(&mut out, &mut scratch);
        // Drained once, after the sleep, as the worker does: blocks, then names.
        let mut t0s = Vec::new();
        feed.drain(|block, _| t0s.push(u64::from_le_bytes(block[24..32].try_into().unwrap())));
        let mut walls = Vec::new();
        feed.names(|delta| {
            if let NameDelta::Wall { from_ns, epoch_ms } = delta {
                walls.push((from_ns, epoch_ms));
            }
        });
        assert_eq!(t0s, vec![before, after]);
        assert_eq!(walls.len(), 2, "the first anchor, and the sleep's: {walls:?}");
        let anchor_at = |at: u64| walls.iter().rev().find(|(from, _)| *from <= at).map(|(_, e)| *e);
        assert_eq!(
            anchor_at(before),
            Some(walls[0].1),
            "the queued frame keeps the anchor before the sleep"
        );
        assert_eq!(anchor_at(after), Some(walls[1].1));
        assert!(walls[1].1.abs_diff(walls[0].1) >= 3_599_000, "{walls:?}");
    }
}
