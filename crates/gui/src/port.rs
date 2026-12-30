//! The ways out of the UI thread's state (ADR-0028, "The outbox"): a
//! [`Port`] is a typed way out whose `deliver` runs on the UI thread, and
//! [`spawn`] is work off the UI thread, owned by the scope that started it
//! and cancelled with it.
//!
//! At K4a the ports deliver at once and nothing is held back: outside any
//! fork, [`Port::post`] calls `deliver` now. Inside a fork (a check) a
//! post reaches nothing and a job never starts, so a check has no effect
//! on the outside world (ADR-0028, rule 5); F3 routes the same calls
//! through the outbox, with no change to component code.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::engine::{Site, Stored};

/// A typed way out, owned by the scope that made it ([`port`]). `Copy`.
///
/// It stays on the UI thread that made it: its `deliver` lives there, so a
/// port is neither `Send` nor `Sync` (another thread hands the UI thread a
/// value through a [`crate::mailbox()`]'s [`crate::Sender`]):
///
/// ```compile_fail
/// fn needs_send<T: Send>(_: T) {}
/// fn to_a_worker(port: gui::Port<u8>) {
///     needs_send(port);
/// }
/// ```
pub struct Port<M: 'static> {
    id: u64,
    ty: PhantomData<fn(M)>,
    /// Of the UI thread that made it: neither `Send` nor `Sync`.
    ui: PhantomData<Rc<()>>,
}

impl<M: 'static> Clone for Port<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: 'static> Copy for Port<M> {}

impl<M: 'static> PartialEq for Port<M> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<M: 'static> Eq for Port<M> {}

impl<M: 'static> fmt::Debug for Port<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Port").field(&self.id).finish()
    }
}

/// A port's `deliver`, the caller's: kept in a [`Stored`].
type Deliver<M> = Box<dyn FnMut(M)>;

/// One port: its `deliver` (kept in the window it was made in), the posts
/// made while it runs, and whether it runs.
struct Entry<M: 'static> {
    deliver: Stored<RefCell<Deliver<M>>>,
    /// Posts made while `deliver` runs: delivered as it returns, never by
    /// entering it again. Empty, it holds no allocation.
    queued: RefCell<VecDeque<M>>,
    running: Cell<bool>,
    /// What owned it when it was made: while that owner leaves, posts are
    /// held for its revival ([`crate::reactive::holds`]).
    owner: Option<crate::reactive::OwnerId>,
    /// Posts held and not yet delivered: a later one waits behind them.
    waiting: Cell<usize>,
}

crate::engine::engine_local! {
    /// Each open port's delivery, by id. A fork reaches none of the live
    /// ones (what it posts reaches nothing) and what it opens goes with it.
    [Fresh] static PORTS: RefCell<Vec<(u64, Rc<dyn Any>)>> = const { RefCell::new(Vec::new()) };
    /// The ports open, by id: what [`Port::is_open`] reads, live and in a
    /// fork alike (a check reads live state; only a post is held back).
    /// A fork closes none (it runs no cleanup) and what it opens goes with
    /// it.
    [Fork(log)] static OPEN: RefCell<crate::engine::ForkMap<u64, ()>> = RefCell::default();
    /// The window each port was made in, by id: retired as it closes
    /// ([`close_window`]).
    [Fresh] static MADE_IN: RefCell<Vec<(u64, Stored<()>)>> = const { RefCell::new(Vec::new()) };
}

/// The ports made, numbered.
static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("port");

/// A port whose `deliver` runs on the UI thread, with no fork open, for
/// each message posted to it ([`Port::post`]).
///
/// Made while a scope runs, it closes as that scope ends; made in a window's
/// code, as the window closes. A post to a closed port is dropped.
///
/// # Panics
/// In a debug build, with neither a scope running nor a window's code (a
/// test's top level): nothing would close it.
#[track_caller]
pub fn port<M: 'static>(deliver: impl FnMut(M) + 'static) -> Port<M> {
    let id = crate::engine::unique_id(&NEXT);
    // Refused (D083): a port never opened, `deliver` and what it captured
    // dropped here; a post to it is dropped.
    let Some(admitted) = crate::engine::admit().admitted() else {
        drop(deliver);
        return Port {
            id,
            ty: PhantomData,
            ui: PhantomData,
        };
    };
    let owner = crate::engine::owner("gui::port");
    let deliver: Deliver<M> = Box::new(deliver);
    let held_by = crate::reactive::owner();
    let entry: Rc<dyn Any> = Rc::new(Entry {
        deliver: Stored::owned(Site::Mail, held_by, RefCell::new(deliver), admitted.clone()),
        queued: RefCell::new(VecDeque::new()),
        running: Cell::new(false),
        owner: held_by,
        waiting: Cell::new(0),
    });
    PORTS.with(|p| p.borrow_mut().push((id, entry)));
    OPEN.with_borrow_mut(|o| o.insert(id, ()));
    MADE_IN.with(|m| {
        m.borrow_mut()
            .push((id, Stored::owned(Site::Mail, held_by, (), admitted)))
    });
    match owner {
        crate::engine::Owner::Scope => crate::reactive::on_release(move || retire(id)),
        crate::engine::Owner::Window | crate::engine::Owner::Nothing => {}
    }
    Port {
        id,
        ty: PhantomData,
        ui: PhantomData,
    }
}

/// Port `id`'s entry, while it is open.
fn entry(id: u64) -> Option<Rc<dyn Any>> {
    PORTS
        .try_with(|p| p.borrow().iter().find(|(of, _)| *of == id).map(|(_, e)| Rc::clone(e)))
        .ok()
        .flatten()
}

/// Close port `id` and let go of its `deliver` and what waits for it, once
/// the lists are let go of (a drop that makes or closes a port finds them
/// free).
fn retire(id: u64) {
    OPEN.try_with(|o| o.with_mut(|o| o.remove(&id))).ok();
    let entry = PORTS
        .try_with(|p| {
            let mut p = p.borrow_mut();
            let i = p.iter().position(|(of, _)| *of == id)?;
            Some(p.remove(i))
        })
        .ok()
        .flatten();
    let made = MADE_IN
        .try_with(|m| {
            let mut m = m.borrow_mut();
            let i = m.iter().position(|(of, _)| *of == id)?;
            Some(m.remove(i))
        })
        .ok()
        .flatten();
    drop((entry, made));
}

/// `window` closes: the ports made in it are retired. How many were.
pub(crate) fn close_window(window: &crate::focus::FocusRoot) -> usize {
    let ids: Vec<u64> = MADE_IN
        .try_with(|m| {
            m.borrow()
                .iter()
                .filter(|(_, made)| made.is_of(window))
                .map(|(id, _)| *id)
                .collect()
        })
        .unwrap_or_default();
    let n = ids.len();
    for id in ids {
        crate::engine::contained(|| retire(id));
    }
    n
}

impl<M: 'static> Port<M> {
    /// Deliver `message`: now, outside any fork. A post made while this
    /// port's `deliver` runs is delivered as it returns, never by entering
    /// it again. Inside a fork, or to a closed port, it is dropped.
    pub fn post(self, message: M) {
        if crate::engine::forking() {
            drop(message);
            return;
        }
        let Some(open) = entry(self.id) else {
            return;
        };
        let Ok(open) = open.downcast::<Entry<M>>() else {
            return;
        };
        // The gate holds its owner (ADR-0036: it leaves, or is pending):
        // the post waits for its release in the queue of work due after
        // layout, at its place (so posts across rows keep the order they
        // were made), and one after it waits behind it. Its owner gone,
        // the post is dropped there.
        if open.waiting.get() != 0
            || matches!(
                open.deliver.hold(),
                Some(crate::engine::Hold::Frozen | crate::engine::Hold::Pending)
            )
        {
            open.waiting.set(open.waiting.get().saturating_add(1));
            let id = self.id;
            /// Counts the post off however it ends: delivered, or dropped.
            struct Waiting<M: 'static>(u64, PhantomData<fn() -> M>);
            impl<M: 'static> crate::engine::Ending for Waiting<M> {
                fn end(self) {
                    if let Some(open) = entry(self.0).and_then(|e| e.downcast::<Entry<M>>().ok()) {
                        open.waiting.set(open.waiting.get().saturating_sub(1));
                    }
                }
            }
            let waiting = crate::engine::Ends::new(Waiting::<M>(id, PhantomData));
            // Kept in the port's window, beside its delivery.
            let held: Box<dyn FnOnce()> = Box::new(move || {
                drop(waiting);
                let open = entry(id).and_then(|e| e.downcast::<Entry<M>>().ok());
                if let Some(open) = open {
                    Self::deliver(id, &open, message);
                }
            });
            crate::component::hold_post(open.deliver.beside(Site::Mail, open.owner, held));
            return;
        }
        Self::deliver(self.id, &open, message);
    }

    /// Deliver `message` through `open`, port `id`'s entry, now (or, while
    /// it delivers, as that delivery returns).
    fn deliver(id: u64, open: &Entry<M>, message: M) {
        if open.running.get() {
            open.queued.borrow_mut().push_back(message);
            return;
        }
        /// Clears `running` however the delivery ends.
        struct Running<'a>(&'a Cell<bool>);
        impl Drop for Running<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        // Each delivery under a catch of its own, as a mailbox's values are:
        // one whose `deliver` panics leaves what it posted to be delivered,
        // in order, before its panic goes on (inside a turn, to the turn's
        // arbiter as it is caught; outside one, the first goes on once the
        // queue is drained). A later post never overtakes a queued one.
        let mut all = crate::engine::Gather::new();
        {
            open.running.set(true);
            let _running = Running(&open.running);
            let mut next = Some(message);
            while let Some(message) = next {
                all.run(|| {
                    open.deliver.call(|d| {
                        if let Ok(mut d) = d.try_borrow_mut() {
                            d(message);
                        }
                    })
                });
                // Closed by what it delivered: what waits is dropped with it.
                if entry(id).is_none() {
                    break;
                }
                next = open.queued.borrow_mut().pop_front();
            }
        }
        all.finish();
    }

    /// Whether it is open: its owner lives, its window too.
    #[must_use]
    pub fn is_open(self) -> bool {
        OPEN.try_with(|o| o.with(|o| o.contains_key(&self.id))).unwrap_or(false)
    }
}

/// A job's cancel token: set as its owner ends or its window closes (at
/// once, whatever a delivery under way holds: it is the closed flag of the
/// job's answer mailbox, [`crate::mailbox()`]), or by [`Task::cancel`]. A
/// job that answered is not cancelled. A job reads it where it can stop
/// early.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// Whether the job was cancelled: its result will be dropped.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn set(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// A job [`spawn`] started.
#[derive(Clone, Debug)]
pub struct Task {
    cancel: Cancel,
    /// Set as its answer is handed to `then`, before `then` runs: a job
    /// that answered is not cancelled, whatever `then` ends.
    answered: Arc<AtomicBool>,
}

impl Task {
    /// Cancel it: its result is dropped, and `then` never runs. Inside a
    /// fork (a check) it cancels nothing: a cancellation is an effect on
    /// the outside world, which a fork's effects never reach (ADR-0028,
    /// rule 5).
    pub fn cancel(&self) {
        if crate::engine::forking() {
            return;
        }
        self.cancel.set();
    }

    /// Whether it was cancelled (by its owner ending too) before it
    /// answered, or never started (inside a fork).
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled() && !self.answered.load(Ordering::Acquire)
    }
}

/// Work off the UI thread, owned by the current scope and cancelled with it
/// (ADR-0026, ADR-0028): `job` runs on a thread of its own, given its
/// cancel token; `then` runs on the UI thread with its result, as a
/// mailbox's handler does, unless the job was cancelled first.
///
/// Inside a fork the job never starts (a check has no effect on the
/// outside world) and the task returned is cancelled. A job that panics
/// ends its thread; its `then` never runs.
///
/// # Panics
/// In a debug build, with neither a scope running nor a window's code, as
/// [`crate::mailbox()`].
#[track_caller]
pub fn spawn<T: Send + 'static>(
    job: impl FnOnce(&Cancel) -> T + Send + 'static,
    then: impl FnOnce(T) + 'static,
) -> Task {
    let cancel = Cancel::default();
    // In a fork, or refused (D083: a closed window's code after its close),
    // no thread starts and the task is cancelled; `job` and `then` with
    // what they captured are dropped here.
    if crate::engine::forking() || matches!(crate::engine::admit(), crate::engine::Admission::Refuse) {
        cancel.set();
        return Task {
            cancel,
            answered: Arc::default(),
        };
    }
    let mut then = Some(then);
    let ended = cancel.clone();
    let answered = Arc::new(AtomicBool::new(false));
    let done = Arc::clone(&answered);
    // Its answer's mailbox is closed by `cancel`'s flag: retired (its owner
    // ended, its window closed), the job is cancelled at once; answered,
    // its sender gone, it ends with the flag unset. Answered is marked
    // before `then` runs: a `then` that ends its own owner (a dialog that
    // closes itself on success) retires the mailbox and sets the flag, and
    // the task stays answered (Codex K4g r3 CHANGED-1).
    let answer = crate::mailbox::closed_by(
        move |value: T| {
            if ended.is_cancelled() {
                return;
            }
            if let Some(then) = then.take() {
                done.store(true, Ordering::Release);
                then(value);
            }
        },
        Arc::clone(&cancel.0),
    );
    let token = cancel.clone();
    let run = move || {
        if !token.is_cancelled() {
            let out = job(&token);
            if !token.is_cancelled() {
                answer.send(out).ok();
            }
        }
    };
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        run();
    });
    #[cfg(not(target_arch = "wasm32"))]
    if app_thread(std::thread::Builder::new().name("gui spawn".to_owned()), Box::new(run)).is_err() {
        cancel.set();
    }
    Task { cancel, answered }
}

/// Start an engine thread that runs app code: a [`spawn`] job, a list's
/// view worker, a window's UI thread. Every such thread starts here. It
/// joins the field replay its starter belongs to, so the app code on it
/// reads the replay's clock and seed as the recorded run read the live ones
/// (class 23). Outside a replay it joins none. A raw `std::thread` the app
/// starts itself joins none either.
///
/// # Errors
/// When the OS refuses the thread ([`std::thread::Builder::spawn`]).
pub(crate) fn app_thread(
    builder: std::thread::Builder,
    run: Box<dyn FnOnce() + Send>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    let replay = crate::field::replay::Member::here();
    builder.spawn(move || {
        replay.enter();
        run();
    })
}

#[cfg(test)]
mod tests;
