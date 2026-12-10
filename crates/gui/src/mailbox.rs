//! Values other threads hand the UI thread: a [`mailbox`] runs its handler
//! on the UI thread with each value sent to it, before the next frame, and
//! the window wakes for it. A handler may write signals, as a click does; a
//! network thread that receives what a screen shows sends it here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};

/// Wakes the window's event loop for the mailbox at an address, from any
/// thread, for what [`Rung`] says.
pub(crate) type Wake = Arc<dyn Fn(Address, Rung) + Send + Sync>;

/// Why a mailbox's bell rang.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rung {
    /// One value was sent: a window's wake sends it through the one
    /// producer of the UI's input (ADR-0033), which logs it where the UI
    /// takes it, in order with the input, and delivers it
    /// ([`deliver_one`]).
    Sent,
    /// Its last sender went. The UI takes this in order with the values
    /// sent to it and may release the handler and its captures ([`let_go`]).
    Ended,
}

/// Which mailbox: the site its maker was called from (a stable hash of the
/// file, line and column) and how many mailboxes that site made before it
/// on this thread. The same app made the same way numbers its mailboxes
/// the same, live and in a replay, whatever else (the devtools, a
/// readback) made one meanwhile: what an input log names a delivery by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Address {
    pub(crate) site: u64,
    pub(crate) nth: u64,
}

/// How one mailbox wakes the window, once per value sent: set once the
/// window runs, with the values sent before that rung for then.
struct Bell {
    at: Address,
    /// The window's wake once set; before it, the values sent and whether
    /// the last sender went, rung for as it is set.
    wake: Mutex<(Option<Wake>, u64, bool)>,
    /// How many values were sent (counted once each is in the channel),
    /// and how many the UI took: with [`Bell::ended`], whether every one
    /// was delivered.
    sent: AtomicU64,
    taken: AtomicU64,
    /// Set as its last sender goes ([`LastSender`]), after every send.
    ended: AtomicBool,
    ordered_end: bool,
    /// In a window, the consumer observes sender retirement at the end notice.
    end_taken: AtomicBool,
    /// Set as the mailbox is retired ([`retire`]: its scope ended, its
    /// window closed), whoever holds its receiver then (a delivery under
    /// way takes them all out): from then on a send is refused at once.
    /// A job's cancel token ([`crate::spawn`]) is this flag.
    closed: Arc<AtomicBool>,
    /// Set as the mailbox is let go of, retired or released: no delivery
    /// will ever look for it again, so its last sender's going rings
    /// nothing ([`LastSender`]). A cancelled job's is closed, not yet let
    /// go of: its last sender's going rings, and that delivery lets it go.
    gone: AtomicBool,
}

impl Bell {
    fn set(&self, wake: Wake) {
        let (unrung, ended) = {
            let mut w = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            w.0 = Some(Arc::clone(&wake));
            (std::mem::take(&mut w.1), std::mem::take(&mut w.2))
        };
        for _ in 0..unrung {
            wake(self.at, Rung::Sent);
        }
        if ended {
            wake(self.at, Rung::Ended);
        }
    }

    fn ring(&self, rung: Rung) {
        let wake = {
            let mut w = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            if w.0.is_none() {
                match rung {
                    Rung::Sent => w.1 = w.1.saturating_add(1),
                    Rung::Ended => w.2 = true,
                }
            }
            w.0.clone()
        };
        if let Some(wake) = wake {
            wake(self.at, rung);
        }
    }

    /// Whether its last sender went and every value sent was taken:
    /// nothing can come again.
    fn done(&self) -> bool {
        self.end_observed() && self.all_taken()
    }

    fn end_observed(&self) -> bool {
        if self.ordered_end {
            self.end_taken.load(Ordering::Relaxed)
        } else {
            self.ended.load(Ordering::Acquire)
        }
    }

    fn all_taken(&self) -> bool {
        self.taken.load(Ordering::Acquire) >= self.sent.load(Ordering::Acquire)
    }
}

pub(crate) fn order_sender_ends() {
    ORDERED_ENDS.with(|ordered| ordered.set(true));
}

/// Sends values to a mailbox's handler on the UI thread; clone it for each
/// thread that sends.
pub struct Sender<T> {
    tx: mpsc::Sender<T>,
    bell: Arc<Bell>,
    /// Shared by every clone: the last one dropped rings the bell once.
    last: Arc<crate::engine::Ends<LastSender>>,
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            bell: Arc::clone(&self.bell),
            last: Arc::clone(&self.last),
        }
    }
}

/// Marks its mailbox ended as the last sender goes, from whatever thread
/// drops it, and rings [`Rung::Ended`] once: the UI lets the mailbox go (a
/// finished or cancelled job's included) once every value sent was
/// delivered, with no value to wake it, rather than at its owner's end
/// ([`let_go`]). Rings nothing for a mailbox already let go of, nor from
/// inside a fork on the UI thread (a fork wakes nothing). An
/// [`crate::engine::Ending`] (ADR-0035, D1): a live mailbox's last sender
/// let go of inside a check rings after the switch back to live; another
/// thread's drop is live and rings at once.
struct LastSender(Arc<Bell>);

impl crate::engine::Ending for LastSender {
    fn end(self) {
        self.0.ended.store(true, Ordering::Release);
        if !self.0.gone.load(Ordering::Acquire) && !crate::engine::forking() {
            self.0.ring(Rung::Ended);
        }
    }
}

/// A send to a mailbox that is gone ([`Sender::send`]): its scope ended,
/// its window closed, or its thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Closed;

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the mailbox is closed")
    }
}

impl std::error::Error for Closed {}

impl<T: Send> Sender<T> {
    #[cfg(test)]
    pub(crate) fn address(&self) -> Address {
        self.bell.at
    }

    /// Hand `value` to the UI thread and wake the window; [`Closed`] once
    /// the mailbox is gone (its scope ended, or its thread), the value
    /// dropped (ADR-0028, "The outbox").
    ///
    /// Sent from the UI thread while a fork is open there (a check,
    /// ADR-0028), it reaches nothing and wakes nothing: what a fork sends
    /// is its own and goes with it, whichever sender it used (one made
    /// before the fork included), and it counts as sent (`Ok`). Another
    /// thread is the outside world, and sends at once.
    pub fn send(&self, value: T) -> Result<(), Closed> {
        if crate::engine::forking() {
            drop(value);
            return Ok(());
        }
        // Retired while a delivery holds its receiver: closed all the same.
        if self.bell.closed.load(Ordering::Acquire) {
            drop(value);
            return Err(Closed);
        }
        self.tx.send(value).map_err(|_| Closed)?;
        self.bell.sent.fetch_add(1, Ordering::AcqRel);
        self.bell.ring(Rung::Sent);
        Ok(())
    }
}

/// What a drain takes: all that arrived, or the one value its wake was rung
/// for, waited for this long.
#[derive(Clone, Copy)]
enum Take {
    All,
    One(std::time::Duration),
}

/// What one drain did: whether anything arrived (a handler ran), and
/// whether the mailbox is done (closed, or every sender gone and nothing
/// left): two facts, as a drain can deliver its last value and find its
/// senders gone in one go.
#[derive(Clone, Copy, Default)]
struct Drained {
    got: bool,
    ended: bool,
}

/// A mailbox's drain ([`Drained`]). Each value's handler runs under the
/// delivery's [`Gather`]: one that panics leaves the next value to be
/// delivered.
type Drain = Box<dyn FnMut(Take, &mut Gather) -> Drained>;

use crate::engine::Gather;

/// One mailbox in [`BOXES`]: its address, its id, its drain (`None` while
/// a delivery has it lent out).
struct Place {
    at: Address,
    id: u64,
    drain: Option<Drain>,
}

/// The mailboxes' drains, in the order made, found by id and by address
/// without a search: a delivery with nothing arrived costs one step per
/// mailbox (Codex K4g r2 3).
#[derive(Default)]
struct Boxes {
    /// By place in the order made.
    by_place: std::collections::BTreeMap<u64, Place>,
    /// Each mailbox's place, by id and by address.
    of_id: crate::hash::Map<u64, u64>,
    of_address: crate::hash::Map<Address, u64>,
    /// The place the next one made takes.
    next: u64,
}

impl Boxes {
    fn insert(&mut self, at: Address, id: u64, drain: Drain) {
        let place = self.next;
        self.next = place.wrapping_add(1);
        self.by_place.insert(
            place,
            Place {
                at,
                id,
                drain: Some(drain),
            },
        );
        self.of_id.insert(id, place);
        self.of_address.insert(at, place);
    }

    /// Mailbox `id`'s place, taken out.
    fn remove(&mut self, id: u64) -> Option<Place> {
        let place = self.of_id.remove(&id)?;
        let out = self.by_place.remove(&place)?;
        if self.of_address.get(&out.at) == Some(&place) {
            self.of_address.remove(&out.at);
        }
        Some(out)
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.by_place.len()
    }
}

impl crate::engine::parts_seal::Sealed for Boxes {}
impl crate::engine::Parts for Boxes {
    /// Each drain (a handler and all it captured) on its own box (S9): two
    /// whose captures panic as they drop are two faults, never one unwind
    /// into another. The maps hold ids and addresses alone.
    /// Every field is named (the drain lint): one added states how it drops.
    fn parts(self, out: &mut Vec<Box<dyn std::any::Any>>) {
        let Self {
            by_place,
            of_id,
            of_address,
            next,
        } = self;
        for (_, place) in by_place {
            let Place { at, id, drain } = place;
            let _ = (at, id);
            if let Some(drain) = drain {
                out.push(Box::new(drain));
            }
        }
        out.push(Box::new(of_id));
        out.push(Box::new(of_address));
        let _ = next;
    }
}

crate::engine::engine_local! {
    /// Each mailbox's drain ([`Boxes`]): runs its handler on what arrived,
    /// says whether anything did. One closes as its scope ends, and is let
    /// go of then ([`retire`]); one whose senders all went, as a delivery
    /// finds it so ([`release`]). Each stays in its place while it is
    /// delivered, its drain lent out: what the handlers do to the list (a
    /// scope's or a window's close retiring the rest) holds for the rest
    /// of the delivery (CLIP P1).
    [Fresh] static BOXES: RefCell<Boxes> = RefCell::new(Boxes::default());
    /// Whether a delivery runs: one a handler asks for inside it runs
    /// nothing ([`run`]).
    [Fresh] static DELIVERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Each mailbox's bell, by id (in the order made): let go of by its id
    /// in one step, so a burst of them costs one step each (Codex K4g r3
    /// h3 4).
    [Fresh] static BELLS: RefCell<std::collections::BTreeMap<u64, Arc<Bell>>> = const { RefCell::new(std::collections::BTreeMap::new()) };
    /// The window each mailbox was made in, by id: retired as it closes
    /// ([`close_window`]), with its handler.
    [Fresh] static MADE_IN: RefCell<std::collections::BTreeMap<u64, crate::engine::Stored<()>>> = const { RefCell::new(std::collections::BTreeMap::new()) };
    /// The running window's wake, for the mailboxes made after it started.
    [Fork] static WAKE: RefCell<Option<Wake>> = const { RefCell::new(None) };
    /// Live windows and recorded replays consume the end notice in queue order.
    [Fork] static ORDERED_ENDS: Cell<bool> = const { Cell::new(false) };
    /// The mailboxes open, by id: one closes as its scope ends. A fork
    /// closes none (it runs no cleanup) and what it opens goes with it.
    [Fork(log)] static OPEN: RefCell<crate::engine::ForkMap<u64, ()>> = RefCell::default();
    /// How many mailboxes each site made ([`Address`]); what a fork makes
    /// is numbered again live.
    [Fork(log)] static MADE: RefCell<crate::engine::ForkMap<u64, u64>> = RefCell::default();
    /// Registry entries looked at on this thread ([`stepped`]): what the
    /// cost tests bound, by count rather than by clock.
    #[cfg(test)]
    [Fresh] static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// One registry entry looked at, or one keyed step on the registry: every
/// walk over [`BOXES`], [`BELLS`] or [`MADE_IN`] counts each entry it
/// visits, so a cost test sees a scan wherever one is added.
fn stepped(n: usize) {
    #[cfg(test)]
    STEPS.with(|s| s.set(s.get().saturating_add(u64::try_from(n).unwrap_or(u64::MAX))));
    #[cfg(not(test))]
    let _ = n;
}

/// The mailboxes as the live registry holds them, with no id: what V2
/// compares between two engines (review r18, decision 6).
#[cfg(test)]
pub(crate) fn registry_summary() -> String {
    let mut made: Vec<(u64, u64)> = MADE.with_borrow(|m| m.iter().map(|(site, n)| (*site, *n)).collect());
    made.sort_unstable();
    format!(
        "open {} made {made:?} boxes {} bells {} made_in {}",
        OPEN.with_borrow(crate::engine::ForkMap::len),
        BOXES.with(|b| b.borrow().len()),
        BELLS.with(|b| b.borrow().len()),
        MADE_IN.with(|m| m.borrow().len()),
    )
}

/// A site's hash ([`Address`]): FNV-1a over its file, line and column,
/// the same in every build of the same source.
fn site_of(at: &std::panic::Location<'_>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let line = at.line().to_le_bytes();
    let column = at.column().to_le_bytes();
    for b in at.file().bytes().chain(line).chain(column) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The mailboxes made, numbered.
static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("mailbox");

/// Whether mailbox `id` is open.
fn is_open(id: u64) -> bool {
    OPEN.try_with(|o| o.with(|o| o.contains_key(&id))).unwrap_or(false)
}

/// Close mailbox `id` and let go of it at once (Codex r13 5): its drain
/// (its handler and all it captured) and its bell, not at a delivery to
/// its address that may never come. One being delivered has its drain
/// lent out: its place goes now, and its delivery, finding it closed, drops
/// the drain. Its senders are refused at once ([`Bell::closed`]). What is let
/// go of is dropped after the lists are let go of, so a drop that makes
/// or closes a mailbox finds them free.
fn retire(id: u64) {
    forget(id, true);
}

/// Let go of mailbox `id`, whose senders all went and whose values were
/// all delivered: as [`retire`], but not closed (a job that answered is
/// not cancelled), and its owner's later end finds nothing to retire.
fn release(id: u64) {
    forget(id, false);
}

/// [`retire`], [`release`]: `closing` marks it closed for its senders.
fn forget(id: u64, closing: bool) {
    stepped(1);
    OPEN.try_with(|o| o.with_mut(|o| o.remove(&id))).ok();
    let drain = BOXES
        .try_with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.remove(id)))
        .ok()
        .flatten();
    let bell = BELLS.try_with(|b| b.borrow_mut().remove(&id)).ok().flatten();
    // Closed now, for every sender, though a delivery holds its receiver.
    if let Some(bell) = &bell {
        bell.gone.store(true, Ordering::Release);
        if closing {
            bell.closed.store(true, Ordering::Release);
        }
    }
    let made_in = MADE_IN
        .try_with(|m| m.try_borrow_mut().ok().and_then(|mut m| m.remove(&id)))
        .ok()
        .flatten();
    drop((drain, bell, made_in));
}

/// `window` closes: the mailboxes made in it are retired with their
/// handlers (ADR-0015, the close order), in its close turn: what arrives
/// after is dropped. How many were.
pub(crate) fn close_window(window: &crate::focus::FocusRoot) -> usize {
    let ids: Vec<u64> = MADE_IN
        .try_with(|m| {
            m.borrow()
                .iter()
                .inspect(|_| stepped(1))
                .filter(|(_, made)| made.is_of(window))
                .map(|(id, _)| *id)
                .collect()
        })
        .unwrap_or_default();
    let mut n = ids.len();
    for id in ids {
        crate::engine::contained(|| retire(id));
    }
    // The ports made in it close in the same step: a port is the mailbox
    // of the UI thread's own posts (ADR-0028).
    n = n.saturating_add(crate::port::close_window(window));
    n
}

/// A mailbox on this (the UI) thread whose `handler` takes each value sent
/// through the returned [`Sender`], in the order sent.
///
/// Made while a scope (a component's, an effect's) runs, it closes when that
/// scope ends: what arrives after is dropped, and its handler, which may
/// write the scope's signals, never runs again.
///
/// The handler runs in the window current where the mailbox is made
/// (`engine::Stored`), whichever window's turn delivers it, as its scope
/// is the one it was made in; the window owns it: as it closes, the
/// mailbox closes, whatever still holds a sender.
///
/// # Panics
/// In a debug build, with neither a scope running nor a window's code (a
/// test's top level): nothing would close it but its senders, which any
/// thread can keep (ADR-0034, S4; review r17, decision 5).
#[track_caller]
pub fn mailbox<T: Send + 'static>(handler: impl FnMut(T) + 'static) -> Sender<T> {
    closed_by(handler, Arc::default())
}

/// [`mailbox`], `closed` set as it is retired (its scope ends, its window
/// closes), at once, whatever holds its receiver then: [`crate::spawn`]'s
/// cancel token, which a job's cancellation sets too.
#[track_caller]
pub(crate) fn closed_by<T: Send + 'static>(handler: impl FnMut(T) + 'static, closed: Arc<AtomicBool>) -> Sender<T> {
    // Admitted first (D083): refused, made by a closed window's code after
    // its close, it is a mailbox closed and retired from the start, made
    // nowhere and numbered at no address: every send is refused, and its
    // handler, with what it captured, is dropped here. A job's cancel
    // token (`closed`) is set.
    let Some(admitted) = crate::engine::admit().admitted() else {
        drop(handler);
        closed.store(true, Ordering::Release);
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let bell = Arc::new(Bell {
            at: Address { site: 0, nth: u64::MAX },
            wake: Mutex::new((None, 0, false)),
            sent: AtomicU64::new(0),
            taken: AtomicU64::new(0),
            ended: AtomicBool::new(false),
            ordered_end: false,
            end_taken: AtomicBool::new(false),
            closed,
            gone: AtomicBool::new(true),
        });
        let last = Arc::new(crate::engine::Ends::new(LastSender(Arc::clone(&bell))));
        return Sender { tx, bell, last };
    };
    // Its owner first, before anything is made: the window it is made in
    // keeps it in `MADE_IN` ([`close_window`]); a scope retires it too.
    let owner = crate::engine::owner("gui::mailbox");
    // What owns it: a value delivered while the gate holds that owner (it
    // leaves, or is pending) waits for its release (ADR-0036).
    let held_by = crate::reactive::owner();
    let handler = Rc::new(crate::engine::Stored::owned(
        crate::engine::Site::Mail,
        held_by,
        RefCell::new(handler),
        admitted.clone(),
    ));
    // Values held and not yet handed over: one that comes after them waits
    // behind them, in order.
    let waiting: Rc<std::cell::Cell<usize>> = Rc::default();
    let here = crate::engine::Stored::owned(crate::engine::Site::Mail, held_by, (), admitted);
    let id = crate::engine::unique_id(&NEXT);
    let site = site_of(std::panic::Location::caller());
    let nth = MADE.with_borrow_mut(|m| {
        let n = m.entry_mut(site);
        let nth = *n;
        *n = nth.saturating_add(1);
        nth
    });
    let at = Address { site, nth };
    OPEN.with_borrow_mut(|o| o.insert(id, ()));
    MADE_IN.with(|m| m.borrow_mut().insert(id, here));
    match owner {
        crate::engine::Owner::Scope => crate::reactive::on_release(move || retire(id)),
        crate::engine::Owner::Window | crate::engine::Owner::Nothing => {}
    }
    let (tx, rx) = mpsc::channel();
    let bell = Arc::new(Bell {
        at,
        wake: Mutex::new((None, 0, false)),
        sent: AtomicU64::new(0),
        taken: AtomicU64::new(0),
        ended: AtomicBool::new(false),
        ordered_end: ORDERED_ENDS.with(Cell::get),
        end_taken: AtomicBool::new(false),
        closed,
        gone: AtomicBool::new(false),
    });
    // One a fork makes goes with it and wakes nothing: its address is
    // numbered again live.
    if !crate::engine::forking()
        && let Some(wake) = WAKE.with(|w| w.borrow().clone())
    {
        bell.set(wake);
    }
    BELLS.with(|b| b.borrow_mut().insert(id, Arc::clone(&bell)));
    let counted = Arc::clone(&bell);
    // Where it was made, for the field profile: a value it delivers is a
    // frame's `Mail` cause, named by this site (ADR-0051 §3.2).
    let field_site = crate::profile::wire::site();
    let drain: Drain = Box::new(move |take, all: &mut Gather| {
        let mut got = false;
        // Each value under a catch of its own: one whose handler panics
        // leaves the next to be delivered (its mailbox is asked whether it
        // is open again, as the handler may close it).
        loop {
            if !is_open(id) {
                return Drained { got, ended: true };
            }
            let value = match take {
                Take::All => rx.try_recv().map_err(|e| e == mpsc::TryRecvError::Disconnected),
                // Its one value delivered: ended if that was the last its
                // last sender sent (no `Ended` wake left to let it go).
                Take::One(_) if got => Err(counted.done()),
                Take::One(wait) => rx
                    .recv_timeout(wait)
                    .map_err(|e| e == mpsc::RecvTimeoutError::Disconnected),
            };
            let value = match value {
                Ok(value) => value,
                // Every sender gone and nothing left: nothing can come
                // again, so it ends, though it delivered a value just now
                // ([`release`]: let go of, not closed). One holding values
                // for its owner's revival ends as the last is delivered.
                Err(true) => {
                    return Drained {
                        got,
                        ended: waiting.get() == 0 && (!counted.ordered_end || counted.end_observed()),
                    };
                }
                Err(false) => break,
            };
            got = true;
            // The gate holds its owner (ADR-0036): the value waits for its
            // release in the queue of work due after layout, at its place,
            // and one after it waits behind it; it is taken as it is
            // delivered. Its owner gone, the value is dropped there.
            if waiting.get() != 0
                || matches!(
                    handler.hold(),
                    Some(crate::engine::Hold::Frozen | crate::engine::Hold::Pending)
                )
            {
                waiting.set(waiting.get().saturating_add(1));
                let (h, waiting, counted) = (Rc::clone(&handler), Rc::clone(&waiting), Arc::clone(&counted));
                /// Counts the value off however it ends: delivered, or
                /// dropped with its owner.
                struct Waiting(Rc<std::cell::Cell<usize>>);
                impl crate::engine::Ending for Waiting {
                    fn end(self) {
                        self.0.set(self.0.get().saturating_sub(1));
                    }
                }
                let waiting = crate::engine::Ends::new(Waiting(waiting));
                // Kept in the mailbox's window, beside its handler.
                let held: Box<dyn FnOnce()> = Box::new(move || {
                    let left = Rc::clone(&waiting.0);
                    drop(waiting);
                    if !is_open(id) {
                        return;
                    }
                    counted.taken.fetch_add(1, Ordering::AcqRel);
                    h.call(|h| {
                        let _mail = crate::profile::wire::mail(field_site);
                        if let Ok(mut h) = h.try_borrow_mut() {
                            h(value);
                        }
                    });
                    // Its last value, its senders gone: let go of.
                    if left.get() == 0 && is_open(id) && counted.done() {
                        release(id);
                    }
                });
                crate::component::hold_post(handler.beside(crate::engine::Site::Mail, held_by, held));
                continue;
            }
            counted.taken.fetch_add(1, Ordering::AcqRel);
            all.run(|| {
                handler.call(|h| {
                    let _mail = crate::profile::wire::mail(field_site);
                    if let Ok(mut h) = h.try_borrow_mut() {
                        h(value);
                    }
                })
            });
        }
        Drained { got, ended: false }
    });
    BOXES.with(|b| b.borrow_mut().insert(at, id, drain));
    let last = Arc::new(crate::engine::Ends::new(LastSender(Arc::clone(&bell))));
    Sender { tx, bell, last }
}

/// Run every handler on what arrived; whether anything did. A handler that
/// makes a mailbox adds it for the next call.
///
/// One delivery is one batch, however many mailboxes' handlers it runs
/// (each under its own catch): what they write runs each effect once, as
/// the batch ends.
pub(crate) fn deliver() -> bool {
    run(None)
}

/// Run the handler of the mailbox at `at` on the one value its wake was
/// rung for (waiting up to `wait` for it: a replay's sender may not have
/// sent it yet), as one delivery; whether one came. The window delivers
/// so, where its one queue hands the wake on in order with the input, and
/// a replay where the log took it (ADR-0033).
pub(crate) fn deliver_one(at: Address, wait: std::time::Duration) -> Delivery {
    if run(Some((at, wait))) {
        Delivery::Arrived
    } else if BOXES.with(|boxes| boxes.borrow().of_address.contains_key(&at)) {
        Delivery::Pending
    } else {
        Delivery::Closed
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum Delivery {
    Arrived,
    Pending,
    #[default]
    Closed,
}

impl Delivery {
    pub(crate) fn got(self) -> bool {
        self == Self::Arrived
    }
}

fn id_at(at: Address) -> Option<u64> {
    BOXES.with(|b| {
        let b = b.borrow();
        b.of_address.get(&at).and_then(|p| b.by_place.get(p)).map(|p| p.id)
    })
}

pub(crate) fn end_can_release(at: Address) -> bool {
    id_at(at).is_some_and(|id| BELLS.with(|b| b.borrow().get(&id).is_some_and(|bell| bell.all_taken())))
}

/// The UI observed the final sender go away. Release the drain once every
/// sent value was delivered, including values held for an owner's revival.
/// Dropping the drain can run the app's destructors.
pub(crate) fn let_go(at: Address) -> bool {
    if crate::engine::forking() {
        return false;
    }
    let id = id_at(at);
    if let Some(id) = id
        && BELLS.with(|b| {
            b.borrow().get(&id).is_some_and(|bell| {
                bell.end_taken.store(true, Ordering::Relaxed);
                bell.done()
            })
        })
    {
        release(id);
    }
    false
}

/// One delivery: every mailbox's handler on all that arrived, or one
/// mailbox's on one value.
fn run(one: Option<(Address, std::time::Duration)>) -> bool {
    // What other threads sent waits in its channel for the next live turn
    // (rule 5 of ADR-0028): a fork runs no handler.
    if crate::engine::forking() {
        return false;
    }
    // A handler that asks for a delivery runs none: the mailboxes this one
    // has yet to reach are its own, in order, and the next is never run
    // inside the one before (Codex K4g r2 2). What arrives meanwhile waits
    // for the next delivery.
    if DELIVERING.with(std::cell::Cell::get) {
        return false;
    }
    /// The delivery under way ([`DELIVERING`]), ended however it ends.
    struct Delivering;
    impl Drop for Delivering {
        fn drop(&mut self) {
            DELIVERING.try_with(|d| d.set(false)).ok();
        }
    }
    DELIVERING.with(|d| d.set(true));
    let _delivering = Delivering;
    /// One mailbox's drain, lent out of its place in [`BOXES`] while it
    /// runs: given back however the run ends (an unwind loses no
    /// receiver), unless its mailbox was retired meanwhile, its place gone
    /// (then dropped here, with no list borrowed), or it ended (then let
    /// go of, [`release`]).
    struct Lent {
        id: u64,
        drain: Option<Drain>,
        ended: bool,
    }
    impl Drop for Lent {
        fn drop(&mut self) {
            let id = self.id;
            let mut drain = self.drain.take();
            if self.ended {
                release(id);
            } else {
                BOXES
                    .try_with(|b| {
                        let mut b = b.borrow_mut();
                        if let Some(place) = b.of_id.get(&id).copied()
                            && let Some(p) = b.by_place.get_mut(&place)
                        {
                            p.drain = drain.take();
                        }
                    })
                    .ok();
            }
            drop(drain);
        }
    }
    // The mailboxes open as the delivery starts, in the order made, each
    // lent out of its place in turn, found by place (no list copied): a
    // close one of their handlers makes retires the rest in place, and
    // they are not delivered (CLIP P1). One made meanwhile, past `until`,
    // waits for the next delivery.
    let (mut from, until) = BOXES.with(|b| {
        let b = b.borrow();
        match one {
            None => (0, b.next),
            Some((at, _)) => b
                .of_address
                .get(&at)
                .map_or((0, 0), |place| (*place, place.wrapping_add(1))),
        }
    });
    // Every mailbox drains, whatever the others held; a closed one is dropped.
    // One batch for the delivery (Opus nit 7, F1 review 8): an effect what
    // several handlers write wakes runs once, on all of it, never on a
    // state between two handlers. Each value's handler under a catch of its
    // own, and the effects the batch runs as it ends under one more: a
    // handler or effect that panics loses no other value or mailbox. Its
    // panic goes to the turn's arbiter as it is caught (ADR-0015, the turn
    // rule; outside a turn, the first goes on once all are drained).
    let mut any = false;
    let mut each = Gather::new();
    let mut end = Gather::new();
    end.run(|| {
        crate::reactive::batch(|| {
            let take = match one {
                None => Take::All,
                Some((_, wait)) => Take::One(wait),
            };
            loop {
                // The next still in its place (one a handler retired
                // before its turn is not delivered).
                let next = BOXES.with(|b| {
                    let mut b = b.borrow_mut();
                    let (place, p) = b.by_place.range_mut(from..until).next()?;
                    Some((*place, p.id, p.drain.take()))
                });
                let Some((place, id, drain)) = next else { break };
                stepped(1);
                from = place.wrapping_add(1);
                let Some(drain) = drain else { continue };
                let mut lent = Lent {
                    id,
                    drain: Some(drain),
                    ended: false,
                };
                if let Some(drain) = lent.drain.as_mut() {
                    let did = drain(take, &mut each);
                    any |= did.got;
                    // Closed, or every sender gone: let go of with its bell.
                    lent.ended = did.ended;
                }
                drop(lent);
            }
        });
    });
    // The handlers' panics came before the batch's end's.
    each.finish();
    end.finish();
    any
}

/// Wake the window with `wake` for each value that arrives and each
/// mailbox whose last sender goes, from now on, and for each before (rung
/// for once it is set).
pub(crate) fn wake_with(wake: Wake) {
    BELLS.with(|b| {
        b.borrow().values().for_each(|bell| {
            stepped(1);
            bell.set(Arc::clone(&wake));
        });
    });
    WAKE.with(|w| *w.borrow_mut() = Some(wake));
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// [`super::mailbox`], made at a test's top level in a scope of the
    /// test's own ([`crate::engine::owned`]); in a scope or a window, by
    /// that. Its site is this one's, the same for every call.
    fn mailbox<T: Send + 'static>(handler: impl FnMut(T) + 'static) -> Sender<T> {
        crate::engine::owned(|| super::mailbox(handler))
    }

    /// A mailbox at a test's top level, with no scope or window to close
    /// it, is refused (review r17, decision 5).
    #[cfg(debug_assertions)]
    #[test]
    fn an_ownerless_mailbox_is_refused() {
        let made = std::panic::catch_unwind(|| drop(super::mailbox(|_: u32| {})));
        let said = made.expect_err("refused");
        let said = said.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(said.contains("no scope running"), "{said}");
    }

    #[test]
    fn what_another_thread_sends_reaches_the_ui_thread_in_order_and_wakes_the_window() {
        let got = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&got);
        let sender = mailbox(move |n: u32| into.borrow_mut().push(n));
        let rings = Arc::new(Mutex::new(Vec::new()));
        let counted = Arc::clone(&rings);
        wake_with(Arc::new(move |_, rung| counted.lock().unwrap().push(rung)));
        std::thread::spawn(move || (1..=3).all(|n| sender.send(n).is_ok()))
            .join()
            .unwrap();
        assert!(got.borrow().is_empty(), "nothing runs off the UI thread");
        assert!(deliver());
        assert_eq!(*got.borrow(), [1, 2, 3]);
        // One per value, and one as the last sender went (the thread's end),
        // which is no value.
        assert_eq!(
            *rings.lock().unwrap(),
            [Rung::Sent, Rung::Sent, Rung::Sent, Rung::Ended]
        );
        assert!(!deliver(), "nothing new arrived");
    }

    /// Codex K4g r3 h3 1: the window's path. A last sender's going rings
    /// `Ended`, not a value: [`let_go`] lets go of the mailbox once every
    /// value sent was delivered, and runs no handler; with values left, the
    /// delivery of the last one lets it go.
    #[test]
    fn a_last_sender_rings_ended_and_is_let_go_of_once_all_was_delivered() {
        let boxes = || BOXES.with(|b| b.borrow().len());
        let held = boxes();
        let rung = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&rung);
        wake_with(Arc::new(move |at, r| into.lock().unwrap().push((at, r))));
        let got = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&got);
        let none = mailbox(|(): ()| {});
        let some = mailbox(move |n: u32| into.borrow_mut().push(n));
        let (quiet, busy) = (none.bell.at, some.bell.at);
        assert!(some.send(1).is_ok() && some.send(2).is_ok());
        std::thread::spawn(move || drop((none, some))).join().unwrap();
        assert_eq!(
            *rung.lock().unwrap(),
            [
                (busy, Rung::Sent),
                (busy, Rung::Sent),
                (quiet, Rung::Ended),
                (busy, Rung::Ended)
            ]
        );
        assert!(!let_go(quiet));
        assert_eq!(boxes(), held + 1, "the one with nothing sent let go of");
        assert!(!let_go(busy));
        assert_eq!(boxes(), held + 1, "two values left to deliver");
        assert!(deliver_one(busy, std::time::Duration::ZERO).got());
        assert_eq!(boxes(), held + 1);
        assert!(deliver_one(busy, std::time::Duration::ZERO).got());
        assert_eq!(boxes(), held, "let go of as its last value was delivered");
        assert_eq!(*got.borrow(), [1, 2]);
    }

    /// K4g r2 (obligations, ADR-0035 D1): a live mailbox's last sender let
    /// go of inside a check wakes nothing from the check; its end runs live
    /// after the switch back, and that delivery lets the mailbox go.
    #[cfg(debug_assertions)]
    #[test]
    fn a_last_sender_let_go_of_in_a_check_rings_after_the_switch_back() {
        let boxes = || BOXES.with(|b| b.borrow().len());
        let held = boxes();
        let sender = mailbox(|_: u32| {});
        let rings = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&rings);
        wake_with(Arc::new(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(boxes(), held + 1);
        let bell = Arc::clone(&sender.bell);
        crate::engine::in_cold_frame(move || drop(sender));
        assert_eq!(rings.load(Ordering::SeqCst), 0, "no wake leaves the check");
        assert!(!bell.ended.load(Ordering::Acquire), "the live end bit waits too");
        crate::engine::run_releases();
        assert!(bell.ended.load(Ordering::Acquire), "the end bit is set live");
        assert_eq!(rings.load(Ordering::SeqCst), 1, "rung live, after it");
        assert!(!deliver(), "no value");
        assert_eq!(boxes(), held, "let go of by that delivery");
    }

    /// Codex r12 7: each value rings its mailbox's address once, those sent
    /// before the window's wake once it is set, and a delivery by address
    /// runs that mailbox's handler on one value, leaving the rest and every
    /// other mailbox for their own rings. A site numbers its mailboxes.
    #[test]
    fn each_value_rings_its_address_once_and_is_delivered_by_it() {
        let got = Rc::new(RefCell::new(Vec::new()));
        let make = |tag: &'static str| {
            let into = Rc::clone(&got);
            mailbox(move |n: u32| into.borrow_mut().push((tag, n)))
        };
        let (a, b) = (make("a"), make("b"));
        assert_eq!(a.bell.at.site, b.bell.at.site, "one site");
        assert_eq!(b.bell.at.nth, a.bell.at.nth + 1, "numbered in order");
        assert!(a.send(1).is_ok() && a.send(2).is_ok() && b.send(3).is_ok());
        let rung = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&rung);
        wake_with(Arc::new(move |at, _| into.lock().unwrap().push(at)));
        assert_eq!(
            *rung.lock().unwrap(),
            [a.bell.at, a.bell.at, b.bell.at],
            "what came before the wake rung once it is set"
        );
        assert!(deliver_one(b.bell.at, std::time::Duration::ZERO).got());
        assert!(deliver_one(a.bell.at, std::time::Duration::ZERO).got());
        assert_eq!(
            *got.borrow(),
            [("b", 3), ("a", 1)],
            "one value, the addressed mailbox's"
        );
        assert!(deliver_one(a.bell.at, std::time::Duration::ZERO).got());
        assert!(!deliver_one(a.bell.at, std::time::Duration::ZERO).got(), "nothing left");
        assert_eq!(*got.borrow(), [("b", 3), ("a", 1), ("a", 2)]);
    }

    /// F1 review 6 (batch runners): a handler that panics loses no other
    /// mailbox; the panic is raised once every mailbox drained, and both
    /// stay open for what comes next.
    #[test]
    fn a_panicking_handler_loses_no_other_mailbox() {
        let got = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&got);
        let fails = mailbox(|_: u32| panic!("a handler fails"));
        let works = mailbox(move |n: u32| into.borrow_mut().push(n));
        assert!(fails.send(1).is_ok() && works.send(2).is_ok());
        let delivered = std::panic::catch_unwind(deliver);
        assert!(delivered.is_err(), "the panic is raised");
        assert_eq!(*got.borrow(), [2], "the other mailbox drained");
        assert!(works.send(3).is_ok());
        drop(fails);
        assert!(deliver());
        assert_eq!(*got.borrow(), [2, 3], "and stays open");
    }

    /// Codex 5 (F1 review 7): an effect a handler's write runs, panicking
    /// as the delivery's batch ends, loses no mailbox: each handler runs
    /// under a catch, and the batch's end under one more, and the boxes are
    /// put back by a guard however `deliver` ends.
    #[test]
    fn an_effect_panicking_as_a_handlers_batch_ends_loses_no_mailbox() {
        let s = crate::Signal::new(0u32);
        crate::Effect::new(move || assert!(s.get() != 1, "an effect fails"));
        let got = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&got);
        let writes = mailbox(move |n: u32| s.set(n));
        let works = mailbox(move |n: u32| into.borrow_mut().push(n));
        assert!(writes.send(1).is_ok() && works.send(2).is_ok());
        let delivered = std::panic::catch_unwind(deliver);
        assert!(delivered.is_err(), "the effect's panic is raised");
        assert_eq!(*got.borrow(), [2], "the other mailbox drained");
        assert!(works.send(3).is_ok() && writes.send(4).is_ok());
        assert!(deliver(), "both still open");
        assert_eq!(*got.borrow(), [2, 3]);
        assert_eq!(s.get(), 4, "the writing one too");
    }

    /// Opus nit 7 (F1 review 8): one delivery is one batch, however many
    /// mailboxes it drains: an effect reading what two handlers write runs
    /// once for both, not once per handler.
    #[test]
    fn an_effect_two_handlers_wake_runs_once_per_delivery() {
        let (a, b) = (crate::Signal::new(0u32), crate::Signal::new(0u32));
        let runs = Rc::new(RefCell::new(Vec::new()));
        let r = Rc::clone(&runs);
        let e = crate::Effect::new(move || r.borrow_mut().push((a.get(), b.get())));
        let first = mailbox(move |n: u32| a.set(n));
        let second = mailbox(move |n: u32| b.set(n));
        assert!(first.send(1).is_ok() && second.send(2).is_ok());
        assert!(deliver());
        assert_eq!(*runs.borrow(), [(0, 0), (1, 2)], "one run for the delivery");
        e.dispose();
    }

    /// Async stays outside the graph: a status signal, fed through a mailbox.
    #[test]
    fn a_status_fed_from_another_thread_runs_an_effect_once_per_delivery() {
        #[derive(Clone, Debug, PartialEq)]
        enum Status {
            Loading,
            Ready(u32),
        }
        let status = crate::Signal::new(Status::Loading);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = Rc::clone(&seen);
        crate::Effect::new(move || s.borrow_mut().push(status.get()));
        let sender = mailbox(move |n: u32| status.set(Status::Ready(n)));
        std::thread::spawn(move || (1..=3).all(|n| sender.send(n).is_ok()))
            .join()
            .unwrap();
        assert!(deliver());
        assert_eq!(
            *seen.borrow(),
            [Status::Loading, Status::Ready(3)],
            "one batch, one run"
        );
    }

    #[test]
    fn a_mailbox_made_in_a_scope_closes_with_it() {
        let scope = crate::Scope::new();
        let (sender, got) = scope.run(|| {
            let got = crate::Signal::new(0_u32);
            (mailbox(move |n: u32| got.set(n)), got)
        });
        assert_eq!(sender.send(1), Ok(()));
        assert!(deliver());
        assert_eq!(got.get(), 1);
        scope.dispose();
        assert_eq!(sender.send(2), Err(Closed), "gone with its scope: nothing to send to");
        assert!(!deliver(), "closed: its handler would write a disposed signal");
    }

    /// Codex r13 5: mailboxes made and closed with their scopes, again and
    /// again, keep nothing: each is let go of as its scope ends, its drain
    /// and its bell, with no delivery to its address.
    #[test]
    fn mailboxes_made_and_closed_again_and_again_keep_nothing() {
        let boxes = || BOXES.with(|b| b.borrow().len());
        let bells = || BELLS.with(|b| b.borrow().len());
        let (held, rung) = (boxes(), bells());
        for _ in 0..1_000 {
            let scope = crate::Scope::new();
            let sender = scope.run(|| mailbox(|_: u32| {}));
            scope.dispose();
            drop(sender);
        }
        assert_eq!((boxes(), bells()), (held, rung), "none kept");
        // One no scope owns goes once its senders all went and nothing is
        // left for it.
        let sender = mailbox(|_: u32| {});
        drop(sender);
        deliver();
        assert_eq!((boxes(), bells()), (held, rung), "nor one whose senders went");
    }

    /// A value whose drop panics: what makes a check's teardown fault.
    #[cfg(debug_assertions)]
    struct Boom;

    #[cfg(debug_assertions)]
    impl Drop for Boom {
        fn drop(&mut self) {
            panic!("a boom's drop");
        }
    }

    crate::engine::engine_local! {
        /// What a check parks, opaque: a boom first, then a sender.
        #[cfg(debug_assertions)]
        [Fresh] static PARKED: RefCell<Vec<Box<dyn std::any::Any>>> = RefCell::new(Vec::new());
    }

    /// ADR-0015 (a window owns what is made in it), F1's handoff: a
    /// mailbox made with no scope, in a window, whose sender a faulted
    /// check forgot (parked in an opaque value a runaway set aside) keeps no
    /// drain or handler once its window closes: what is sent after is
    /// handled by nothing.
    #[cfg(debug_assertions)]
    #[test]
    fn a_scope_less_mailbox_a_faulted_check_pinned_ends_with_its_window() {
        let boxes = || BOXES.with(|b| b.borrow().len());
        let mut window = crate::app::Pipeline::new(|| crate::element::Element::Empty, false);
        let held = boxes();
        let got = Rc::new(std::cell::Cell::new(0_u32));
        let into = Rc::clone(&got);
        let mut made = None;
        window.act("make", || made = Some(mailbox(move |n: u32| into.set(into.get() + n))));
        let sender = made.expect("made");
        assert_eq!(boxes(), held + 1);
        let parked = sender.clone();
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::engine::in_cold_frame(|| {
                PARKED.with_borrow_mut(|v| {
                    v.push(Box::new(Boom));
                    v.push(Box::new(parked.clone()));
                });
            });
        }));
        assert!(p.is_err(), "the check faults at the boom");
        drop(parked);
        assert!(sender.send(1).is_ok());
        assert!(deliver(), "open while its window is");
        assert_eq!(got.get(), 1);
        assert_eq!(window.close(), Ok(()));
        assert_eq!(boxes(), held, "its drain went with its window");
        assert_eq!(
            sender.send(2),
            Err(Closed),
            "closed with its window: nothing to send to"
        );
        assert!(!deliver());
        assert_eq!(got.get(), 1, "its handler never runs again");
    }

    /// A mailbox only a cold frame made goes with it: nothing drains it
    /// after, however often the check runs, and what is sent to it is
    /// never handled.
    #[cfg(debug_assertions)]
    #[test]
    fn a_mailbox_a_cold_frame_made_leaves_no_drain() {
        let live = mailbox(|_: u32| {});
        let boxes = || BOXES.with(|b| b.borrow().len());
        let bells = || BELLS.with(|b| b.borrow().len());
        let (held, rung) = (boxes(), bells());
        let got = Rc::new(std::cell::Cell::new(0_u32));
        let mut senders = Vec::new();
        for _ in 0..3 {
            let _cold = crate::engine::ColdFrame::begin();
            let into = Rc::clone(&got);
            senders.push(mailbox(move |n: u32| into.set(into.get() + n)));
        }
        assert_eq!((boxes(), bells()), (held, rung), "no drain kept, none piled up");
        assert!(
            senders.iter().all(|s| s.send(1).is_err()),
            "sent to nothing: the cold mailboxes are gone"
        );
        assert!(live.send(1).is_ok());
        assert!(deliver(), "the live mailbox delivers");
        assert_eq!(got.get(), 0, "the cold mailboxes' handlers never run");
    }

    /// A sender made before a fork and used in it (ADR-0028, the capture
    /// test): what the fork sends goes with it, delivered to nothing and
    /// waking nothing, and a delivery the fork asks for runs no handler.
    #[cfg(debug_assertions)]
    #[test]
    fn what_a_fork_sends_through_a_sender_it_captured_goes_with_it() {
        let got = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&got);
        let sender = mailbox(move |n: u32| into.borrow_mut().push(n));
        let rings = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&rings);
        wake_with(Arc::new(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        }));
        // Sent live, waiting for the next delivery.
        assert!(sender.send(1).is_ok());
        let captured = sender.clone();
        {
            let _cold = crate::engine::ColdFrame::begin();
            assert_eq!(captured.send(2), Ok(()), "counts as sent");
            assert!(!deliver(), "a fork delivers nothing");
        }
        assert_eq!(rings.load(Ordering::SeqCst), 1, "the fork's send woke nothing");
        assert!(got.borrow().is_empty(), "no handler ran in the fork");
        assert!(deliver());
        assert_eq!(*got.borrow(), [1], "what was sent live, not what the fork sent");
        assert!(sender.send(3).is_ok());
        assert!(deliver());
        assert_eq!(*got.borrow(), [1, 3], "the mailbox works live after");
    }

    /// Says, as it drops, whether its window was visible then: inside the
    /// close turn of a hidden window, `false`.
    struct Says(Rc<std::cell::Cell<Option<bool>>>);
    impl Drop for Says {
        fn drop(&mut self) {
            self.0.set(Some(crate::environment::window_visible()));
        }
    }

    fn pipe() -> crate::app::Pipeline {
        crate::app::Pipeline::new(|| crate::element::Element::Empty, false)
    }

    /// CLIP P1, the hooks' half: one hook run closes window A; A's hook
    /// queued after it is cancelled in A's close turn, never dropped later
    /// in B's (the confirmed repro, kept).
    #[test]
    fn a_hook_a_run_has_not_reached_is_cancelled_in_its_windows_close() {
        let a: Rc<RefCell<Option<crate::app::Pipeline>>> = Rc::new(RefCell::new(Some(pipe())));
        let mut b = pipe();
        let seen = Rc::new(std::cell::Cell::new(None));
        let a2 = Rc::clone(&a);
        b.act("queue closer", move || {
            crate::reactive::Scope::detached().run(move || {
                crate::component::after_layout(move || {
                    if let Some(a) = a2.borrow_mut().as_mut() {
                        assert_eq!(a.close(), Ok(()));
                    }
                });
            });
        });
        let says = Says(Rc::clone(&seen));
        if let Some(a) = a.borrow_mut().as_mut() {
            a.act("hide and queue", move || {
                crate::environment::set_window_visible(false);
                crate::reactive::Scope::detached().run(move || {
                    crate::component::after_layout(move || std::hint::black_box(&says).0.set(None));
                });
            });
        }
        b.act("run hooks", || {
            crate::component::run_post();
        });
        assert_eq!(seen.get(), Some(false), "A's hook went inside A's close turn");
    }

    /// CLIP P1, the mailboxes' half: one handler closes window A; A's
    /// mailbox, later in the same delivery, is retired in A's close turn
    /// (its handler, and what it captured, dropped there) and never runs.
    #[test]
    fn a_mailbox_a_delivery_has_not_reached_is_retired_in_its_windows_close() {
        let a: Rc<RefCell<Option<crate::app::Pipeline>>> = Rc::new(RefCell::new(Some(pipe())));
        let mut b = pipe();
        let seen = Rc::new(std::cell::Cell::new(None));
        let ran = Rc::new(std::cell::Cell::new(false));
        let a2 = Rc::clone(&a);
        let mut closer = None;
        b.act("make closer", || {
            closer = Some(crate::reactive::Scope::detached().run(move || {
                super::mailbox(move |(): ()| {
                    if let Some(a) = a2.borrow_mut().as_mut() {
                        assert_eq!(a.close(), Ok(()));
                    }
                })
            }));
        });
        let says = Says(Rc::clone(&seen));
        let into = Rc::clone(&ran);
        let mut victim = None;
        if let Some(a) = a.borrow_mut().as_mut() {
            a.act("hide and make", || {
                crate::environment::set_window_visible(false);
                victim = Some(crate::reactive::Scope::detached().run(move || {
                    super::mailbox(move |(): ()| {
                        std::hint::black_box(&says);
                        into.set(true);
                    })
                }));
            });
        }
        let (closer, victim) = (closer.expect("made"), victim.expect("made"));
        assert!(closer.send(()).is_ok());
        assert!(victim.send(()).is_ok());
        b.act("deliver", || {
            deliver();
        });
        assert!(!ran.get(), "A's handler never ran after A closed");
        assert_eq!(seen.get(), Some(false), "A's handler went inside A's close turn");
        assert_eq!(victim.send(()), Err(Closed), "closed with its window");
    }

    /// A mailbox whose last value is delivered in the same drain that finds
    /// every sender gone is let go of in that drain: its handler, and what
    /// it captured, dropped (Codex K4g r2 1).
    #[test]
    fn one_frame_does_not_release_disconnected_handler() {
        let mut window =
            crate::app::Scenario::measuring(|| crate::element::Element::Empty, 80, 80, 1.0).expect("a scenario");
        let owner = crate::reactive::Scope::detached();
        let capture = Rc::new(());
        let retained = Rc::clone(&capture);
        let sender = owner.run(|| {
            super::mailbox(move |(): ()| {
                std::hint::black_box(&retained);
            })
        });
        assert!(sender.send(()).is_ok());
        drop(sender);
        window.frame("deliver").expect("a frame");
        assert_eq!(Rc::strong_count(&capture), 1, "its handler was let go of");
        owner.dispose();
    }

    /// A hook that runs the hooks itself does not run the next one before
    /// it returns: the hooks an outer run claimed are its own (Codex K4g
    /// r2 2).
    #[test]
    fn recursive_layout() {
        let owner = crate::reactive::Scope::detached();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let a = Rc::clone(&seen);
        let b = Rc::clone(&seen);
        owner.run(|| {
            crate::component::after_layout(move || {
                a.borrow_mut().push("A started");
                crate::component::run_post();
                a.borrow_mut().push("A finished");
            });
            crate::component::after_layout(move || b.borrow_mut().push("B"));
        });
        crate::component::run_post();
        assert_eq!(*seen.borrow(), ["A started", "A finished", "B"]);
        owner.dispose();
    }

    /// The same for mail: a handler that delivers does not run the next
    /// mailbox's handler before it returns.
    #[test]
    fn a_handler_that_delivers_runs_no_other_handler_inside_it() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let a = Rc::clone(&seen);
        let b = Rc::clone(&seen);
        let first = mailbox(move |(): ()| {
            a.borrow_mut().push("A started");
            deliver();
            a.borrow_mut().push("A finished");
        });
        let second = mailbox(move |(): ()| b.borrow_mut().push("B"));
        assert!(first.send(()).is_ok());
        assert!(second.send(()).is_ok());
        deliver();
        assert_eq!(*seen.borrow(), ["A started", "A finished", "B"]);
    }

    /// Registry entries looked at on this thread so far ([`stepped`]).
    fn steps() -> u64 {
        STEPS.with(std::cell::Cell::get)
    }

    /// A delivery with nothing arrived costs at most linear time in the
    /// mailboxes open (Codex K4g r2 3, measured quadratic: 258 ms a frame
    /// at 8,000): counted, not timed (no load makes it flake), one step
    /// per mailbox and a constant, at 1,000 and at 8,000.
    #[test]
    fn an_idle_delivery_costs_linear_time_in_the_mailboxes() {
        let owner = crate::reactive::Scope::detached();
        let mut senders = Vec::new();
        let mut cost = |n: usize| {
            owner.run(|| {
                while senders.len() < n {
                    senders.push(super::mailbox(|(): ()| {}));
                }
            });
            let before = steps();
            assert!(!deliver(), "nothing arrived");
            steps() - before
        };
        let (small, large) = (cost(1_000), cost(8_000));
        assert!(small <= 1_000 + 8, "1k: {small} steps");
        assert!(large <= 8_000 + 8, "8k: {large} steps");
        assert!(large <= 8 * small + 8, "1k: {small}, 8k: {large} steps");
        owner.dispose();
    }

    /// How a burst of `n` mailboxes is let go of: every sender dropped and
    /// one delivery, their scope's end, or their window's close.
    #[derive(Clone, Copy, Debug)]
    enum Burst {
        Senders,
        Scope,
        Window,
    }

    /// Letting go of a burst of mailboxes costs at most linear time in
    /// them: each is found by its id, not by a search of what is left
    /// (Codex K4g r3 h3 4, measured quadratic: 569 ms a frame for 8,000
    /// whose senders all went; a `retain` over `MADE_IN` per release).
    /// Counted, not timed: a few steps per mailbox, the same at 1,000 and
    /// at 8,000, whichever way they go; and every one goes.
    #[test]
    fn letting_go_of_a_burst_costs_linear_time_in_the_mailboxes() {
        let boxes = || BOXES.with(|b| b.borrow().len());
        let cost = |n: usize, burst: Burst| {
            let held = boxes();
            let before;
            match burst {
                Burst::Senders | Burst::Scope => {
                    let owner = crate::reactive::Scope::detached();
                    let senders: Vec<_> = owner.run(|| (0..n).map(|_| super::mailbox(|(): ()| {})).collect());
                    if matches!(burst, Burst::Senders) {
                        drop(senders);
                        before = steps();
                        assert!(!deliver(), "no value");
                        let took = steps() - before;
                        assert_eq!(boxes(), held, "{burst:?}: all let go of");
                        owner.dispose();
                        return took;
                    }
                    before = steps();
                    owner.dispose();
                    let took = steps() - before;
                    assert_eq!(boxes(), held, "{burst:?}: all let go of");
                    drop(senders);
                    took
                }
                Burst::Window => {
                    let mut window = pipe();
                    let mut senders = Vec::new();
                    window.act("make", || {
                        senders = (0..n).map(|_| super::mailbox(|(): ()| {})).collect()
                    });
                    before = steps();
                    assert_eq!(window.close(), Ok(()));
                    let took = steps() - before;
                    assert_eq!(boxes(), held, "{burst:?}: all let go of");
                    assert!(senders.iter().all(|s| s.send(()).is_err()), "closed with the window");
                    took
                }
            }
        };
        for burst in [Burst::Senders, Burst::Scope, Burst::Window] {
            let (small, large) = (cost(1_000, burst), cost(8_000, burst));
            assert!(
                small <= 3 * 1_000 + 8 && large <= 3 * 8_000 + 8 && large <= 8 * small + 8,
                "{burst:?}: 1k: {small}, 8k: {large} steps"
            );
        }
    }
}
