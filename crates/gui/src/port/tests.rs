use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use super::*;
use crate::reactive::Scope;

/// A post is delivered now, in order; one made while `deliver` runs waits
/// for it to return and is never delivered by entering it again.
#[test]
fn a_post_is_delivered_at_once_and_a_post_inside_deliver_waits() {
    let scope = Scope::detached();
    let got: Rc<RefCell<Vec<String>>> = Rc::default();
    let into = Rc::clone(&got);
    let me: Rc<RefCell<Option<Port<u32>>>> = Rc::default();
    let again = Rc::clone(&me);
    let p = scope.run(|| {
        port(move |n: u32| {
            into.borrow_mut().push(format!("in {n}"));
            if n == 1
                && let Some(p) = *again.borrow()
            {
                p.post(2);
            }
            into.borrow_mut().push(format!("out {n}"));
        })
    });
    *me.borrow_mut() = Some(p);
    p.post(1);
    assert_eq!(*got.borrow(), ["in 1", "out 1", "in 2", "out 2"], "never re-entered");
    p.post(3);
    assert_eq!(got.borrow().len(), 6, "delivered at once");
    scope.dispose();
}

/// A port closes with its scope: a post after is dropped, its `deliver`
/// let go of.
#[test]
fn a_port_closes_with_its_scope() {
    let scope = Scope::detached();
    let got = Rc::new(RefCell::new(0_u32));
    let into = Rc::clone(&got);
    let p = scope.run(|| port(move |n: u32| *into.borrow_mut() += n));
    p.post(1);
    assert!(p.is_open());
    scope.dispose();
    assert!(!p.is_open());
    p.post(10);
    assert_eq!(*got.borrow(), 1, "nothing delivered after its scope ended");
    assert_eq!(Rc::strong_count(&got), 1, "its deliver was let go of");
}

/// Inside a check a post reaches nothing (ADR-0028, rule 5), and a port the
/// check makes is gone with it.
#[cfg(debug_assertions)]
#[test]
fn a_check_posts_nothing_and_its_ports_go_with_it() {
    let scope = Scope::detached();
    let got = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&got);
    let p = scope.run(|| port(move |n: u32| into.borrow_mut().push(n)));
    let made = crate::testing::in_check(move || {
        p.post(1);
        let inner = Scope::detached().run(|| port(|_: u32| {}));
        inner.post(2);
        inner
    });
    assert!(got.borrow().is_empty(), "the check's post reached nothing");
    assert!(!made.is_open(), "the check's own port went with it");
    p.post(3);
    assert_eq!(*got.borrow(), [3]);
    scope.dispose();
}

/// `then` runs on the UI thread, at a delivery, with the job's result.
#[test]
fn a_job_answers_on_the_ui_thread() {
    let scope = Scope::detached();
    let got = Rc::new(RefCell::new(None));
    let into = Rc::clone(&got);
    let ui = std::thread::current().id();
    let task = scope.run(|| {
        spawn(
            move |_| std::thread::current().id(),
            move |id| *into.borrow_mut() = Some(id),
        )
    });
    let mut waited = 0;
    while got.borrow().is_none() && waited < 500 {
        crate::mailbox::deliver();
        std::thread::sleep(Duration::from_millis(2));
        waited += 1;
    }
    let ran_on = got.borrow().expect("the answer came");
    assert_ne!(ran_on, ui, "the job ran off the UI thread");
    assert!(!task.is_cancelled());
    scope.dispose();
}

/// A job's owner ending cancels it: its token is set, its answer dropped.
#[test]
fn a_job_is_cancelled_with_its_scope() {
    let scope = Scope::detached();
    let (go, wait) = mpsc::channel::<()>();
    let (seen, saw) = mpsc::channel::<bool>();
    let ran = Rc::new(RefCell::new(false));
    let into = Rc::clone(&ran);
    let task = scope.run(|| {
        spawn(
            move |cancel| {
                wait.recv().ok();
                seen.send(cancel.is_cancelled()).ok();
            },
            move |()| *into.borrow_mut() = true,
        )
    });
    scope.dispose();
    assert!(task.is_cancelled(), "cancelled as its scope ended");
    go.send(()).ok();
    assert_eq!(saw.recv_timeout(Duration::from_secs(5)), Ok(true), "the job saw it");
    std::thread::sleep(Duration::from_millis(20));
    crate::mailbox::deliver();
    assert!(!*ran.borrow(), "its answer never ran");
}

/// A check that cancels a live task cancels nothing (ADR-0028: a fork's
/// effects go with it): neither the live handle nor the job sees it (Codex
/// K4g r1 1).
#[cfg(debug_assertions)]
#[test]
fn codex_cancel_inside_check() {
    let s = Scope::detached();
    let (tx, rx) = mpsc::channel::<()>();
    let (done, seen) = mpsc::channel::<bool>();
    let task = s.run(|| {
        spawn(
            move |c| {
                rx.recv().ok();
                done.send(c.is_cancelled()).ok();
            },
            |()| {},
        )
    });
    let copy = task.clone();
    crate::testing::in_check(move || copy.cancel());
    tx.send(()).ok();
    let worker = seen.recv_timeout(Duration::from_secs(5)).expect("the job reported");
    let live = task.is_cancelled();
    s.dispose();
    assert_eq!((live, worker), (false, false));
}

/// A scope disposed by a handler while a delivery holds every mailbox: its
/// mailboxes refuse a send at once, and its job is cancelled at once, not
/// when the delivery puts the receivers back (Codex K4g r1 2).
#[test]
fn codex_dispose_during_delivery() {
    use std::cell::Cell;
    let owner = Scope::detached();
    let (go, wait) = mpsc::channel::<()>();
    let (report, worker) = mpsc::channel::<bool>();
    let task = owner.run(|| {
        spawn(
            move |c| {
                wait.recv().ok();
                report.send(c.is_cancelled()).ok();
            },
            |()| {},
        )
    });
    let victim = owner.run(|| crate::mailbox::mailbox(|(): ()| {}));
    let host = Scope::detached();
    let observed = Rc::new(Cell::new(None));
    let slot = Rc::clone(&observed);
    let closer = host.run(|| {
        crate::mailbox::mailbox(move |(): ()| {
            owner.dispose();
            let accepted = victim.send(()).is_ok();
            go.send(()).ok();
            let saw = worker.recv_timeout(Duration::from_secs(5)).unwrap_or(false);
            slot.set(Some((accepted, task.is_cancelled(), saw)));
        })
    });
    assert!(closer.send(()).is_ok());
    crate::mailbox::deliver();
    host.dispose();
    assert_eq!(observed.get(), Some((false, true, true)));
}

/// A `deliver` that posts and then panics: what it posted is delivered
/// before the panic goes on, so a later post never overtakes it (Codex
/// K4g r1 4).
#[test]
fn codex_panic_fifo() {
    use std::cell::Cell;
    let s = Scope::detached();
    let me = Rc::new(Cell::new(None::<Port<u8>>));
    let cb = Rc::clone(&me);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = Rc::clone(&seen);
    let port = s.run(|| {
        port(move |v: u8| {
            out.borrow_mut().push(v);
            if v == 1 {
                if let Some(p) = cb.get() {
                    p.post(2);
                }
                panic!("delivery one panics");
            }
        })
    });
    me.set(Some(port));
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| port.post(1)));
    assert!(first.is_err(), "the panic went on");
    port.post(3);
    assert_eq!(*seen.borrow(), [1, 2, 3]);
    s.dispose();
}

/// The same, with nothing posted after: the queued post is not left
/// waiting for a next post that may never come (Opus K4g r1 1).
#[test]
fn a_panic_in_deliver_leaves_the_queue_for_the_next_post() {
    use std::cell::Cell;
    let s = Scope::detached();
    let me = Rc::new(Cell::new(None::<Port<u8>>));
    let cb = Rc::clone(&me);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = Rc::clone(&seen);
    let port = s.run(|| {
        port(move |v: u8| {
            out.borrow_mut().push(v);
            if v == 1 {
                if let Some(p) = cb.get() {
                    p.post(2);
                    p.post(3);
                }
                panic!("delivery one panics");
            }
        })
    });
    me.set(Some(port));
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| port.post(1)));
    assert!(first.is_err(), "the panic went on");
    assert_eq!(
        *seen.borrow(),
        [1, 2, 3],
        "the queue was drained before the panic went on"
    );
    s.dispose();
}

/// A job that answered, its owner alive, is not cancelled: completion is
/// not cancellation (Codex K4g r1 5).
#[test]
fn codex_completed_job_cancelled() {
    use std::cell::Cell;
    let owner = Scope::detached();
    let answered = Rc::new(Cell::new(false));
    let flag = Rc::clone(&answered);
    let task = owner.run(|| spawn(|_| (), move |()| flag.set(true)));
    for _ in 0..500 {
        crate::mailbox::deliver();
        if answered.get() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // The job's sender is gone by now: the drain finds it disconnected.
    std::thread::sleep(Duration::from_millis(20));
    crate::mailbox::deliver();
    assert_eq!(
        (answered.get(), owner.is_alive(), task.is_cancelled()),
        (true, true, false)
    );
    owner.dispose();
}

/// Inside a check no job starts.
#[cfg(debug_assertions)]
#[test]
fn a_check_starts_no_job() {
    let (tx, rx) = mpsc::channel::<()>();
    let cancelled = crate::testing::in_check(move || {
        Scope::detached()
            .run(|| {
                spawn(
                    move |_| {
                        tx.send(()).ok();
                    },
                    |()| {},
                )
            })
            .is_cancelled()
    });
    assert!(cancelled, "the task never started");
    assert!(rx.recv_timeout(Duration::from_millis(50)).is_err(), "no job ran");
}

/// Its owner ending after the answer ran does not make it cancelled: an
/// answered job's mailbox is let go of as it answers (Codex K4g r2 1).
#[test]
fn owner_after_answer() {
    use std::cell::Cell;
    let mut window =
        crate::app::Scenario::measuring(|| crate::element::Element::Empty, 80, 80, 1.0).expect("a scenario");
    let owner = Scope::detached();
    let answered = Rc::new(Cell::new(false));
    let observed = Rc::clone(&answered);
    let task = owner.run(|| spawn(|_| (), move |()| observed.set(true)));
    for _ in 0..500 {
        std::thread::sleep(Duration::from_millis(2));
        window.frame("deliver").expect("a frame");
        if answered.get() {
            break;
        }
    }
    assert!(answered.get());
    owner.dispose();
    assert!(!task.is_cancelled(), "its owner's end marked an answered job cancelled");
}

/// An answer whose `then` ends its own owner (a dialog that closes itself
/// on success) leaves the task answered, not cancelled: completion is
/// marked before `then` runs (Codex K4g r3 CHANGED-1).
#[test]
fn answer_closes_own_scope() {
    use std::cell::Cell;
    let mut window =
        crate::app::Scenario::measuring(|| crate::element::Element::Empty, 80, 80, 1.0).expect("a scenario");
    let owner = Scope::detached();
    let got = Rc::new(Cell::new(None));
    let out = Rc::clone(&got);
    let task = owner.run(|| {
        spawn(
            |_| 17_u32,
            move |answer| {
                out.set(Some(answer));
                owner.dispose();
            },
        )
    });
    for _ in 0..500 {
        std::thread::sleep(Duration::from_millis(2));
        window.frame("deliver").expect("a frame");
        if got.get().is_some() {
            break;
        }
    }
    assert_eq!(
        (got.get(), owner.is_alive(), task.is_cancelled()),
        (Some(17), false, false)
    );
}

/// A cancellation before the answer arrives still keeps `then` from
/// running (the control for [`answer_closes_own_scope`]).
#[test]
fn a_task_cancelled_before_its_answer_never_answers() {
    use std::cell::Cell;
    let owner = Scope::detached();
    let (go, wait) = mpsc::channel::<()>();
    let ran = Rc::new(Cell::new(false));
    let into = Rc::clone(&ran);
    let task = owner.run(|| {
        spawn(
            move |_| {
                wait.recv().ok();
                1_u8
            },
            move |_| into.set(true),
        )
    });
    task.cancel();
    go.send(()).ok();
    std::thread::sleep(Duration::from_millis(20));
    crate::mailbox::deliver();
    assert!(!ran.get(), "a cancelled job's then ran");
    assert!(task.is_cancelled());
    owner.dispose();
}

/// The mailboxes' records on this thread, how many each list holds (not
/// how many each site made, which only grows).
fn records() -> String {
    let all = crate::mailbox::registry_summary();
    let open = all.split(" made ").next().unwrap_or_default().to_owned();
    let rest = all.split(" boxes ").nth(1).unwrap_or_default();
    format!("{open} boxes {rest}")
}

/// The wakes the mailboxes ring from now on, kept as a window's queue
/// keeps them.
type Wakes = std::sync::Arc<std::sync::Mutex<Vec<(crate::mailbox::Address, crate::mailbox::Rung)>>>;

fn window_wakes() -> Wakes {
    let rung = Wakes::default();
    let into = std::sync::Arc::clone(&rung);
    crate::mailbox::wake_with(std::sync::Arc::new(move |at, r| {
        into.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((at, r))
    }));
    rung
}

/// Hand each wake rung so far on as the window does: a value to its
/// delivery, a last sender's going to `let_go`, unlogged. How many.
fn as_the_window(wakes: &Wakes) -> usize {
    let all: Vec<_> = std::mem::take(&mut *wakes.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    for (at, rung) in &all {
        match rung {
            crate::mailbox::Rung::Sent => {
                crate::mailbox::deliver_one(*at, Duration::from_millis(100));
            }
            crate::mailbox::Rung::Ended => {
                crate::mailbox::let_go(*at);
            }
        }
    }
    all.len()
}

/// The window's own path, one wake per delivery (`deliver_one`): a job
/// that answered leaves no record of its mailbox once each wake it rang is
/// delivered, its owner still alive (Opus K4g r2 2).
#[test]
fn a_job_answered_through_its_wakes_leaves_no_record() {
    let rung = window_wakes();
    let before = records();
    let owner = Scope::detached();
    let got = Rc::new(RefCell::new(None));
    let into = Rc::clone(&got);
    let (done, finished) = mpsc::channel::<()>();
    let task = owner.run(|| {
        spawn(
            move |_| {
                // Its answer is sent, and its sender dropped, after this.
                let _done = done;
                7_u32
            },
            move |n| *into.borrow_mut() = Some(n),
        )
    });
    // The job's thread ended: its answer sent, its sender dropped.
    assert!(finished.recv_timeout(Duration::from_secs(5)).is_err());
    std::thread::sleep(Duration::from_millis(20));
    as_the_window(&rung);
    assert_eq!(*got.borrow(), Some(7));
    assert_eq!(records(), before, "its mailbox was let go of");
    assert!(!task.is_cancelled());
    owner.dispose();
    assert!(!task.is_cancelled());
}

/// The same for a job cancelled before it answered: it sends nothing, and
/// its mailbox is let go of all the same, its owner still alive.
#[test]
fn a_cancelled_job_leaves_no_record() {
    let rung = window_wakes();
    let before = records();
    let owner = Scope::detached();
    let ran = Rc::new(RefCell::new(false));
    let into = Rc::clone(&ran);
    let (go, wait) = mpsc::channel::<()>();
    let (done, finished) = mpsc::channel::<()>();
    let task = owner.run(|| {
        spawn(
            move |_| {
                let _done = done;
                wait.recv().ok();
            },
            move |()| *into.borrow_mut() = true,
        )
    });
    task.cancel();
    go.send(()).ok();
    assert!(finished.recv_timeout(Duration::from_secs(5)).is_err());
    std::thread::sleep(Duration::from_millis(20));
    assert!(as_the_window(&rung) > 0, "the job's end rang its bell");
    assert!(!*ran.borrow(), "its answer never ran");
    assert_eq!(records(), before, "its mailbox was let go of");
    owner.dispose();
}

/// A check reads whether a port is open as live code does; only what it
/// posts is held back (ADR-0028, rule 5; Opus K4g r2 1).
#[cfg(debug_assertions)]
#[test]
fn a_check_sees_a_live_port_as_open() {
    let scope = Scope::detached();
    let p = scope.run(|| port(|_: u32| {}));
    assert!(crate::testing::in_check(move || p.is_open()), "open in a check");
    scope.dispose();
    assert!(!crate::testing::in_check(move || p.is_open()), "closed in a check");
}
