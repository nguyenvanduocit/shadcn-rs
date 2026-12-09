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
use super::site::{Name, Names, PageName, Pages, Sites};
use super::tally::Entry;

/// The blocks a pool holds (§4: 64 × 8 KB).
pub(crate) const POOL_BLOCKS: usize = 64;
/// Blocks waiting that wake the consumer, whatever the time since the last wake.
pub(crate) const WAKE_PENDING: usize = 48;
/// Frame time between wakes while frames flow: at most 4 a second (D300).
pub(crate) const WAKE_EVERY_NS: u64 = 250_000_000;

type Buf = Box<[u8]>;

/// What both sides read: counted; the UI side never waits on a lock.
#[derive(Debug, Default)]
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
    /// The thread that waits ([`Feed::wait`]): the last to wait, so a feed
    /// handed to a new consumer thread is woken there.
    waiter: Mutex<Option<std::thread::Thread>>,
}

impl Shared {
    fn wake(&self) {
        self.wakes.fetch_add(1, Ordering::Relaxed);
        if !self.woken.swap(true, Ordering::AcqRel) {
            // The UI side only tries the lock: a consumer registering now
            // reads `woken` after it registers, so it misses no wake.
            if let Ok(waiter) = self.waiter.try_lock()
                && let Some(t) = waiter.as_ref()
            {
                t.unpark();
            }
        }
    }
}

/// How far each interner's delta was sent.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sent {
    sites: usize,
    names: usize,
    pages: usize,
}

/// The UI thread's side of a pool, attached by [`Sink::attach`].
#[derive(Debug)]
pub(crate) struct Out {
    free: Receiver<Buf>,
    filled: SyncSender<Buf>,
    names: Sender<NameDelta>,
    shared: Arc<Shared>,
    /// The frame time of the last wake; `None` before the first.
    woke_at: Option<u64>,
    sent: Sent,
}

impl Drop for Out {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Release);
        self.shared.woken.store(false, Ordering::Release);
        self.shared.wake();
    }
}

impl Out {
    /// Write a frame's record and attribution into a free block and hand
    /// it on; counted as dropped when no block is free. `at` is the frame's
    /// time, for the wake rule. Whether the consumer is still there.
    pub(crate) fn write(
        &mut self,
        record: &FrameRecord,
        entries: &[Entry],
        scratch: &mut BlockScratch,
        at: u64,
    ) -> bool {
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

    /// Send what the interners added since the last call (§4.4).
    pub(crate) fn send_names(&mut self, sites: &Sites, names: &Names, pages: &Pages) {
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
    /// or on another thread, does nothing.
    pub fn attach(self) {
        let out = self.0.lock().ok().and_then(|mut o| o.take());
        if let Some(out) = out {
            super::wire::attach(out);
        }
    }
}

/// The consumer's side of a pool ([`pool`]): blocks to read, interner
/// deltas, and the counts D300 judges. Read it off the UI thread.
#[derive(Debug)]
pub struct Feed {
    filled: Receiver<Buf>,
    free: SyncSender<Buf>,
    names: Receiver<NameDelta>,
    shared: Arc<Shared>,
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
    let out = Out {
        free: free_rx,
        filled: filled_tx,
        names: names_tx,
        shared: Arc::clone(&shared),
        woke_at: None,
        sent: Sent::default(),
    };
    (
        Sink(Arc::new(Mutex::new(Some(out)))),
        Feed {
            filled: filled_rx,
            free: free_tx,
            names: names_rx,
            shared,
        },
    )
}

impl Feed {
    /// Call `f` with each filled block, oldest first, then give it back to
    /// the pool; how many. A block is a frame's 384-byte `FrameRecord`
    /// followed by its attribution block (ADR-0051 §4.1, §4.2; the layouts
    /// are in `tools/fixtures/field/README.md`). Never blocks.
    pub fn drain(&mut self, mut f: impl FnMut(&[u8])) -> usize {
        let f: &mut dyn FnMut(&[u8]) = &mut f;
        self.drain_dyn(f)
    }

    fn drain_dyn(&mut self, f: &mut dyn FnMut(&[u8])) -> usize {
        let mut n = 0usize;
        while let Ok(buf) = self.filled.try_recv() {
            self.shared.pending.fetch_sub(1, Ordering::AcqRel);
            // Given back however `f` ends, a panic included (class 1).
            let lent = Lent {
                buf: Some(buf),
                free: &self.free,
            };
            if let Some(buf) = &lent.buf {
                f(block_bytes(buf));
            }
            n = n.saturating_add(1);
            drop(lent);
        }
        n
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

    /// Wait, with no timer, until the UI side wakes this consumer: `true`,
    /// blocks are waiting (or the UI side just went: drain them). `false`
    /// once the UI side is gone and its last wake was taken: nothing more
    /// comes. The thread that calls it is the one woken, whichever thread
    /// waited before (a feed handed to a restarted worker waits there).
    pub fn wait(&self) -> bool {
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
            std::thread::park();
        }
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

    /// Blocks filled and not yet drained.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.shared.pending.load(Ordering::Acquire)
    }

    /// Whether the UI side is gone: after a last [`Self::drain`], nothing more comes.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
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
        /// Its name: a component type, `<other>` or `…` (a fold).
        name: &'static str,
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
