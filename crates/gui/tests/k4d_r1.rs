//! K4d review round 1: every reviewer repro, kept as a regression test.
//!
//! - A (class 16, a flag shared across owners): a parked effect is
//!   released only by the commit of the control node it waits for, never
//!   by another root's resolve, another window's frame, or a resolve that
//!   stopped at its idle deadline.
//! - B (class 15, state gated per mechanism): nothing owned by a leaving
//!   (frozen) row runs while its exit plays, whichever way the engine
//!   reaches user code: effect, render, callback, hook after layout,
//!   timer, mailbox, port, a job's answer. Held work runs on revival, in
//!   order, and is dropped with the row.
//! - C: an exit's end does not hang on its node's source reading cleanly.
//! - D (class 13): reviving a cleared list costs O(rows) key compares.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{Owner, Priority, each, set_idle_budget, show, with_priority};
use gui::prelude::*;
use gui::{Animation, Div, Effect, Element, Root, Scope, Signal, div, on_cleanup, text};

const EXIT_MS: f32 = 200.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

fn scenario(f: impl Fn() -> Element + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 400, 300, 1.0).expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    s
}

fn leaving(d: Div) -> Div {
    d.duration_ms(EXIT_MS).exit_animation(Animation::exit().fade(0.0))
}

fn shows(s: &Scenario, t: &str) -> bool {
    gui::inspect::find_text(&s.last().nodes, t).is_some()
}

fn wait(s: &mut Scenario, time: Duration) {
    s.wait(time);
    s.settle().expect("settled");
}

fn act(s: &mut Scenario, what: &str, f: impl FnOnce()) {
    s.act(what.to_owned(), f);
    s.settle().expect("settled");
}

// ---------------------------------------------------------------- A

/// A tree whose `show` branch holds an effect that must never see `open`
/// false: its branch leaves (frozen) before the effect could run again.
fn branch_watching(open: Signal<bool>, seen: &Rc<Cell<bool>>) -> impl Fn() -> Element + 'static {
    let seen = Rc::clone(seen);
    move || {
        let seen = Rc::clone(&seen);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let seen = Rc::clone(&seen);
                    Effect::new(move || {
                        if !open.get() {
                            seen.set(true);
                        }
                    });
                    leaving(div()).width(50.0).height(20.0).child(text("branch"))
                },
            ))
            .into_element()
    }
}

/// Codex r1 1: another root's resolve releases nothing of this one's.
#[test]
fn another_root_cannot_release_a_leaving_effect() {
    let open = Signal::new(true);
    let seen = Rc::new(Cell::new(false));
    let scope = Scope::new();
    let root = scope.run(|| Root::new(branch_watching(open, &seen)));
    let other = scope.run(|| Root::new(|| div().into_element()));
    let _ = root.resolve();
    let _ = other.resolve();
    open.set(false);
    assert!(!seen.get());
    let _ = other.resolve();
    let _ = root.resolve();
    assert!(!seen.get(), "the removed branch observed open=false");
    scope.dispose();
}

/// A: two windows; a frame of the other window releases nothing of this
/// one's.
#[test]
fn another_windows_frame_cannot_release_a_leaving_effect() {
    let open = Signal::new(true);
    let seen = Rc::new(Cell::new(false));
    let mut a = scenario(branch_watching(open, &seen));
    let mut b = scenario(|| div().child(text("other")).into_element());
    a.act("close".to_owned(), || open.set(false));
    b.act("a frame of the other window".to_owned(), || {});
    b.settle().expect("settled");
    assert!(!seen.get(), "the other window's frame released the branch's effect");
    a.settle().expect("settled");
    assert!(!seen.get(), "its own commit froze it first");
}

/// A: a resolve stopped at its idle deadline leaves the commit pending,
/// and the effects waiting for it wait on.
#[test]
fn a_resolve_stopped_at_its_idle_deadline_releases_nothing() {
    let open = Signal::new(true);
    let seen = Rc::new(Cell::new(false));
    let scope = Scope::new();
    let root = scope.run(|| Root::new(branch_watching(open, &seen)));
    let _ = root.resolve();
    set_idle_budget(Duration::ZERO);
    with_priority(Priority::Idle, || open.set(false));
    let _ = root.resolve();
    assert!(!seen.get(), "a resolve that did not commit released the effect");
    set_idle_budget(ms(4));
    let _ = root.resolve();
    let _ = root.resolve();
    assert!(!seen.get());
    scope.dispose();
}

// ---------------------------------------------------------------- B

/// Opus r1 1: a leaving row's timer does not run while its exit plays.
#[test]
fn a_leaving_rows_timer_runs_while_it_is_frozen() {
    let rows = Signal::new(vec![1_u32, 2]);
    let fired = Rc::new(Cell::new(0_u32));
    let cleaned = Rc::new(Cell::new(0_u32));
    let (f, c) = (Rc::clone(&fired), Rc::clone(&cleaned));
    let mut s = scenario(move || {
        let (f, c) = (Rc::clone(&f), Rc::clone(&c));
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |row| {
                    let k = row.key();
                    if k == 2 {
                        let f = Rc::clone(&f);
                        let _ = gui::clock::after(ms(100), move || bump(&f));
                        let c = Rc::clone(&c);
                        on_cleanup(move || bump(&c));
                    }
                    leaving(div()).width(100.0).height(20.0).child(text(format!("r{k}")))
                },
            ))
            .into_element()
    });
    wait(&mut s, ms(20));
    act(&mut s, "drop 2", || rows.set(vec![1]));
    wait(&mut s, ms(130));
    assert!(shows(&s, "r2"), "still leaving");
    assert_eq!(cleaned.get(), 0, "not torn down yet");
    assert_eq!(fired.get(), 0, "a frozen row's timer ran while its exit plays");
    wait(&mut s, ms(400));
    assert_eq!(cleaned.get(), 1);
    assert_eq!(fired.get(), 0, "dropped with its row");
}

/// Opus r1 1: the timer of a branch that leaves never sees the state it
/// leaves for.
#[test]
fn a_leaving_branchs_timer_sees_the_state_it_leaves_for() {
    let sel: Signal<Option<u32>> = Signal::new(Some(7));
    let mut s = scenario(move || {
        div()
            .child(show(
                move || sel.with(Option::is_some),
                move || {
                    let _ = gui::clock::after(ms(100), move || {
                        let _ = sel.get_untracked().expect("never read without a selection");
                    });
                    leaving(div()).width(100.0).height(20.0).child(text("b"))
                },
            ))
            .into_element()
    });
    act(&mut s, "deselect", || sel.set(None));
    s.wait(ms(150));
    assert!(s.settle().is_ok());
}

/// B: a timer that fell due while its row left runs on revival.
#[test]
fn a_held_timer_runs_on_revival() {
    let open = Signal::new(true);
    let fired = Rc::new(Cell::new(0_u32));
    let f = Rc::clone(&fired);
    let mut s = scenario(move || {
        let f = Rc::clone(&f);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let f = Rc::clone(&f);
                    let _ = gui::clock::after(ms(100), move || bump(&f));
                    leaving(div()).width(100.0).height(20.0).child(text("t"))
                },
            ))
            .into_element()
    });
    wait(&mut s, ms(20));
    act(&mut s, "close", || open.set(false));
    wait(&mut s, ms(120));
    assert_eq!(fired.get(), 0, "held");
    act(&mut s, "reopen", || open.set(true));
    wait(&mut s, ms(10));
    assert_eq!(fired.get(), 1, "run once revived");
}

/// B: a mailbox made in a leaving row delivers nothing while it leaves;
/// what was sent is delivered on revival, in order.
#[test]
fn a_leaving_rows_mail_waits_for_its_revival() {
    let open = Signal::new(true);
    let got: Rc<RefCell<Vec<u32>>> = Rc::default();
    let sender: Rc<RefCell<Option<gui::Sender<u32>>>> = Rc::default();
    let (g, tx) = (Rc::clone(&got), Rc::clone(&sender));
    let mut s = scenario(move || {
        let (g, tx) = (Rc::clone(&g), Rc::clone(&tx));
        div()
            .child(show(
                move || open.get(),
                move || {
                    let g = Rc::clone(&g);
                    *tx.borrow_mut() = Some(gui::mailbox(move |v: u32| g.borrow_mut().push(v)));
                    leaving(div()).width(100.0).height(20.0).child(text("m"))
                },
            ))
            .into_element()
    });
    let send = |v: u32| {
        let tx = sender.borrow().clone().expect("made");
        assert!(tx.send(v).is_ok());
    };
    send(1);
    wait(&mut s, ms(5));
    assert_eq!(*got.borrow(), [1]);
    act(&mut s, "close", || open.set(false));
    send(2);
    send(3);
    wait(&mut s, ms(20));
    assert_eq!(*got.borrow(), [1], "nothing delivered while it leaves");
    act(&mut s, "reopen", || open.set(true));
    wait(&mut s, ms(5));
    assert_eq!(*got.borrow(), [1, 2, 3], "delivered on revival, in order");
}

/// B: a port made in a leaving row delivers nothing while it leaves.
#[test]
fn a_leaving_rows_port_waits_for_its_revival() {
    let open = Signal::new(true);
    let got: Rc<RefCell<Vec<u32>>> = Rc::default();
    let port: Rc<Cell<Option<gui::Port<u32>>>> = Rc::default();
    let (g, p) = (Rc::clone(&got), Rc::clone(&port));
    let mut s = scenario(move || {
        let (g, p) = (Rc::clone(&g), Rc::clone(&p));
        div()
            .child(show(
                move || open.get(),
                move || {
                    let g = Rc::clone(&g);
                    p.set(Some(gui::port(move |v: u32| g.borrow_mut().push(v))));
                    leaving(div()).width(100.0).height(20.0).child(text("p"))
                },
            ))
            .into_element()
    });
    let post = |v: u32| port.get().expect("made").post(v);
    post(1);
    act(&mut s, "close", || open.set(false));
    post(2);
    post(3);
    assert_eq!(*got.borrow(), [1], "nothing delivered while it leaves");
    act(&mut s, "reopen", || open.set(true));
    assert_eq!(*got.borrow(), [1, 2, 3], "delivered on revival, in order");
}

/// B: a job's answer to a leaving row waits for its revival. (A job an
/// effect started is the effect's: the effect runs again as its row is
/// revived, D037, which cancels it as any run again does.)
#[test]
fn a_jobs_answer_to_a_leaving_row_waits() {
    let open = Signal::new(true);
    let got = Rc::new(Cell::new(0_u32));
    let g = Rc::clone(&got);
    // The job answers only once the row has started to leave.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = Rc::new(RefCell::new(Some(held)));
    // The job tells it is about to answer (its answer is sent right after).
    let (answering, answered) = std::sync::mpsc::channel::<()>();
    let mut s = scenario(move || {
        let (g, held, answering) = (Rc::clone(&g), Rc::clone(&held), answering.clone());
        div()
            .child(show(
                move || open.get(),
                move || {
                    if let Some(wait) = held.borrow_mut().take() {
                        let g = Rc::clone(&g);
                        let answering = answering.clone();
                        let _ = gui::spawn(
                            move |_| {
                                wait.recv().ok();
                                answering.send(()).ok();
                                5_u32
                            },
                            move |v| g.set(v),
                        );
                    }
                    leaving(div()).width(100.0).height(20.0).child(text("j"))
                },
            ))
            .into_element()
    });
    act(&mut s, "close", || open.set(false));
    release.send(()).expect("the job waits");
    answered.recv_timeout(Duration::from_secs(10)).expect("the job answers");
    // Real time for the answer to reach the mailbox.
    std::thread::sleep(ms(50));
    for _ in 0..20 {
        wait(&mut s, ms(5));
    }
    assert_eq!(got.get(), 0, "no answer while it leaves");
    act(&mut s, "reopen", || open.set(true));
    for _ in 0..20 {
        wait(&mut s, ms(5));
    }
    assert_eq!(got.get(), 5, "answered on revival");
}

/// B: a component inside a leaving row renders nothing while it leaves.
#[test]
fn a_leaving_rows_component_does_not_render() {
    let open = Signal::new(true);
    let value = Signal::new(0_u32);
    let renders = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&renders);
    let mut s = scenario(move || {
        let r = Rc::clone(&r);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let r = Rc::clone(&r);
                    leaving(div())
                        .width(100.0)
                        .height(20.0)
                        .child(gui::component((), move |_: gui::Ctx<()>| {
                            let r = Rc::clone(&r);
                            move || {
                                bump(&r);
                                text(format!("v{}", value.get())).into_element()
                            }
                        }))
                },
            ))
            .into_element()
    });
    let before = renders.get();
    act(&mut s, "close", || open.set(false));
    act(&mut s, "write while it leaves", || value.set(1));
    assert_eq!(renders.get(), before, "a frozen component rendered");
    act(&mut s, "reopen", || open.set(true));
    assert!(shows(&s, "v1"), "rendered once revived");
}

/// B: a hook after layout queued by a leaving row's owner runs on revival.
#[test]
fn a_leaving_rows_hook_after_layout_waits() {
    let open = Signal::new(true);
    let owner: Rc<Cell<Option<Owner>>> = Rc::default();
    let ran = Rc::new(Cell::new(0_u32));
    let o = Rc::clone(&owner);
    let mut s = scenario(move || {
        let o = Rc::clone(&o);
        div()
            .child(show(
                move || open.get(),
                move || {
                    o.set(Owner::current());
                    leaving(div()).width(100.0).height(20.0).child(text("h"))
                },
            ))
            .into_element()
    });
    act(&mut s, "close", || open.set(false));
    let r = Rc::clone(&ran);
    act(&mut s, "queue a hook", || {
        owner.get().expect("an owner").after_layout(move || bump(&r))
    });
    wait(&mut s, ms(20));
    assert_eq!(ran.get(), 0, "held while it leaves");
    act(&mut s, "reopen", || open.set(true));
    assert_eq!(ran.get(), 1, "run on revival");
}

// ---------------------------------------------------------------- C

/// Codex r1 2: a source panic at an exit's deadline does not strand the row.
#[test]
fn deadline_survives_source_panic() {
    let open = Signal::new(true);
    let fault = Signal::new(false);
    let ends = Rc::new(Cell::new(0_u32));
    let count = Rc::clone(&ends);
    let mut s = Scenario::measuring(
        move || {
            let count = Rc::clone(&count);
            div()
                .child(show(
                    move || {
                        assert!(!fault.get(), "source fault");
                        open.get()
                    },
                    move || {
                        let count = Rc::clone(&count);
                        on_cleanup(move || bump(&count));
                        leaving(div())
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(false);
    s.play_motion();
    s.settle().expect("settled");
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    // The source's fault and the frames after it may fail: what counts is
    // that the exit still ends.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.act("fault", || fault.set(true));
        s.settle().ok();
    }))
    .ok();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.wait(Duration::from_secs(1));
        s.settle().ok();
    }))
    .ok();
    s.settle().ok();
    assert_eq!(ends.get(), 1, "the row was torn down once its exit ended");
}

// ---------------------------------------------------------------- D

/// Key compares made (only `revival_scales` makes keys of this kind).
static CMPS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, Eq)]
struct Key(u32);

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        CMPS.fetch_add(1, Ordering::Relaxed);
        self.0 == other.0
    }
}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

fn revive_cost(n: u32) -> usize {
    let active = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(each(
                    move || (0..if active.get() { n } else { 0 }).collect(),
                    |v| Key(*v),
                    |_| div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0)),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(false);
    s.play_motion();
    s.settle().expect("settled");
    s.act("clear", || active.set(false));
    s.settle().expect("settled");
    CMPS.store(0, Ordering::Relaxed);
    s.act("revive", || active.set(true));
    s.settle().expect("settled");
    CMPS.load(Ordering::Relaxed)
}

/// Codex r1 3: reviving a cleared list costs key compares linear in rows.
#[test]
fn revival_scales() {
    let (a, b) = (revive_cost(128), revive_cost(256));
    assert!(b < a.saturating_mul(3), "128 rows: {a}, 256 rows: {b}");
    let big = revive_cost(8_192);
    assert!(big <= 8 * 8_192, "8k rows: {big} compares");
}
