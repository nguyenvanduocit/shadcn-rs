//! K4d's failure-class tests (docs/failure-classes.md), each run with the
//! cold check on, and the referee's proofs. A red run of each class test is
//! the same test under [`Suppress::NoLeave`] (the tree before K4d: a
//! removed row is torn down at once), shown failing by
//! `every_class_test_fails_on_the_tree_before_k4d`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use super::super::control::{Suppress, due_len, presence_stats, suppress};
use super::super::{Callback, dynamic_view, each, show};
use crate::element::{Div, Element, IntoElement, div, text};
use crate::reactive::{Effect, Signal};
use crate::styled::Styled;
use crate::{Animation, Scenario, on_cleanup};

const EXIT_MS: f32 = 200.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 400, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    s
}

fn leaving(d: Div) -> Div {
    d.duration_ms(EXIT_MS).exit_animation(Animation::exit().fade(0.0))
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

#[test]
fn clearing_hidden_rows_uses_two_membership_lookups_per_row() {
    for n in [64_u32, 256] {
        let rows = Signal::new((0..n).collect::<Vec<_>>());
        let ended = Rc::new(RefCell::new(Vec::new()));
        let cleaned = Rc::clone(&ended);
        let mut s = scenario(move || {
            let cleaned = Rc::clone(&cleaned);
            div()
                .display(crate::Display::None)
                .child(each(
                    move || rows.get(),
                    |key| *key,
                    move |row| {
                        let key = row.key();
                        let cleaned = Rc::clone(&cleaned);
                        on_cleanup(move || cleaned.borrow_mut().push(key));
                        leaving(div()).size(1.0)
                    },
                ))
                .into_element()
        });
        let before = presence_stats().hidden_lookups;
        act(&mut s, "clear the hidden list", || rows.set(Vec::new()));
        let lookups = presence_stats().hidden_lookups.saturating_sub(before);
        assert_eq!(*ended.borrow(), (0..n).rev().collect::<Vec<_>>());
        assert_eq!(lookups, u64::from(n).saturating_mul(2), "{n} hidden rows");
    }
}

fn shows(s: &Scenario, t: &str) -> bool {
    s.last()
        .walk()
        .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), t).is_some())
        .is_some()
}

/// Let `time` pass and draw the frame of then (a wait alone draws none).
fn wait(s: &mut Scenario, time: Duration) {
    s.wait(time);
    s.settle().expect("settled");
}

fn act(s: &mut Scenario, what: &str, f: impl FnOnce()) {
    s.act(what.to_owned(), f);
    s.settle().expect("settled");
}

/// Run `test` with `fault` injected into every live commit.
fn with_fault(fault: Option<Suppress>, test: impl FnOnce()) {
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            suppress(None);
        }
    }
    suppress(fault);
    let _off = Off;
    test();
}

/// Whether `test` panics (an assertion, or the cold check).
fn fails(test: impl FnOnce()) -> Option<String> {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(test));
    caught.err().map(|p| {
        p.downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

// --- Class 1: panic part-way. ---

/// A leaving row's cleanup panics as its exit ends: every other row that
/// ends with it is torn down all the same, once, and the node stays whole.
fn a_cleanup_panic_as_exits_end_tears_every_row_down_once() {
    let rows = Signal::new(vec![1_u32, 2, 3]);
    let ended: Rc<RefCell<Vec<u32>>> = Rc::default();
    let e = Rc::clone(&ended);
    let mut s = scenario(move || {
        let e = Rc::clone(&e);
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |row| {
                    let k = row.key();
                    let e = Rc::clone(&e);
                    on_cleanup(move || {
                        e.borrow_mut().push(k);
                        assert!(k != 2, "row 2's cleanup panics");
                    });
                    leaving(div()).width(100.0).height(20.0).child(text(format!("r{k}")))
                },
            ))
            .into_element()
    });
    act(&mut s, "clear", || rows.set(Vec::new()));
    wait(&mut s, ms(50));
    assert!(ended.borrow().is_empty(), "they leave, none torn down");
    let _ = fails(|| wait(&mut s, ms(400)));
    s.settle().ok();
    assert_eq!(*ended.borrow(), [3, 2, 1], "each once, the last placed first");
    act(&mut s, "a row again", || rows.set(vec![7]));
    assert!(shows(&s, "r7"), "the node commits as before");
    wait(&mut s, ms(400));
    assert_eq!(ended.borrow().len(), 3);
}

// --- Class 2: re-entry. ---

/// A leaving row's cleanup writes its node's source as its exit ends: the
/// commit that tears it down is whole first; the write is the next commit's.
fn a_cleanup_that_writes_the_source_as_its_exit_ends() {
    let rows = Signal::new(vec![1_u32]);
    let cleaned = Rc::new(Cell::new(0_u32));
    let c = Rc::clone(&cleaned);
    let mut s = scenario(move || {
        let c = Rc::clone(&c);
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |row| {
                    let k = row.key();
                    let c = Rc::clone(&c);
                    on_cleanup(move || {
                        bump(&c);
                        if k == 1 {
                            rows.set(vec![9]);
                        }
                    });
                    leaving(div()).width(100.0).height(20.0).child(text(format!("r{k}")))
                },
            ))
            .into_element()
    });
    act(&mut s, "drop 1", || rows.set(Vec::new()));
    wait(&mut s, ms(50));
    assert!(shows(&s, "r1"), "leaving");
    assert_eq!(cleaned.get(), 0, "its scope lives while it leaves");
    wait(&mut s, ms(400));
    s.settle().expect("settled");
    assert!(!shows(&s, "r1") && shows(&s, "r9"), "torn down, then 9 mounted");
    assert_eq!(cleaned.get(), 1, "once");
}

/// A callback of a leaving row answers `None`; revived, it runs again.
fn a_leaving_rows_callback_answers_none() {
    let open = Signal::new(true);
    let cb: Rc<RefCell<Option<Callback<u32, u32>>>> = Rc::default();
    let c = Rc::clone(&cb);
    let made = Rc::new(Cell::new(0_u32));
    let m = Rc::clone(&made);
    let mut s = scenario(move || {
        let (c, m) = (Rc::clone(&c), Rc::clone(&m));
        div()
            .child(show(
                move || open.get(),
                move || {
                    bump(&m);
                    *c.borrow_mut() = Some(Callback::new(|x: u32| x.saturating_add(1)));
                    leaving(div()).width(100.0).height(20.0).child(text("cb"))
                },
            ))
            .into_element()
    });
    let call = |cb: &Rc<RefCell<Option<Callback<u32, u32>>>>| cb.borrow().as_ref().and_then(|f| f.call(1));
    assert_eq!(call(&cb), Some(2));
    act(&mut s, "close", || open.set(false));
    assert!(shows(&s, "cb"), "leaving");
    assert_eq!(call(&cb), None, "frozen: no run");
    act(&mut s, "reopen", || open.set(true));
    assert_eq!(call(&cb), Some(2), "revived: runs");
    assert_eq!(made.get(), 1, "the callback the first mount made");
}

// --- Class 3: disposal mid-flight and after. ---

/// An effect of a leaving row runs nothing while it leaves, once on its
/// revival, and never again once its row is torn down.
fn a_leaving_rows_effect_waits_and_ends_with_it() {
    let open = Signal::new(true);
    let value = Signal::new(0_u32);
    let runs = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&runs);
    let mut s = scenario(move || {
        let r = Rc::clone(&r);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let r = Rc::clone(&r);
                    let _ = Effect::new(move || {
                        let _ = value.get();
                        bump(&r);
                    });
                    leaving(div()).width(100.0).height(20.0).child(text("fx"))
                },
            ))
            .into_element()
    });
    assert_eq!(runs.get(), 1, "its first run");
    let revives = presence_stats().revives;
    act(&mut s, "close", || open.set(false));
    assert!(shows(&s, "fx"), "it leaves");
    act(&mut s, "write while it leaves", || value.set(1));
    assert_eq!(runs.get(), 1, "frozen: not woken");
    act(&mut s, "reopen", || open.set(true));
    assert_eq!(runs.get(), 2, "thawed: once against current state");
    assert_eq!(
        presence_stats().revives.saturating_sub(revives),
        1,
        "revived, not mounted again"
    );
    act(&mut s, "close for good", || open.set(false));
    wait(&mut s, ms(400));
    s.settle().expect("settled");
    assert!(!shows(&s, "fx"));
    act(&mut s, "write once it is gone", || value.set(2));
    assert_eq!(runs.get(), 2, "disposed with its row");
}

// --- Class 4: unordered iteration. ---

/// Rows whose exits end in one frame are torn down in the node's order,
/// the last placed first, whatever order they left in.
fn exits_ending_together_tear_down_in_the_nodes_order() {
    let rows = Signal::new(vec![1_u32, 2, 3, 4, 5]);
    let ended: Rc<RefCell<Vec<u32>>> = Rc::default();
    let e = Rc::clone(&ended);
    let mut s = scenario(move || {
        let e = Rc::clone(&e);
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |row| {
                    let k = row.key();
                    let e = Rc::clone(&e);
                    on_cleanup(move || e.borrow_mut().push(k));
                    leaving(div()).width(100.0).height(20.0).child(text(format!("r{k}")))
                },
            ))
            .into_element()
    });
    // 2 and 4 leave first, then the rest in the same frame as each other.
    act(&mut s, "drop 2 and 4", || rows.set(vec![1, 3, 5]));
    act(&mut s, "drop the rest", || rows.set(Vec::new()));
    wait(&mut s, ms(50));
    assert!(ended.borrow().is_empty());
    wait(&mut s, ms(400));
    s.settle().expect("settled");
    assert_eq!(*ended.borrow(), [5, 4, 3, 2, 1], "the node's order, reversed");
}

// --- Class 7: nesting. ---

/// A `show` leaving with an `each` inside: the rows freeze with it, and a
/// revival brings them back as they were, no view run again.
fn a_branch_holding_a_list_leaves_and_comes_back_whole() {
    let open = Signal::new(true);
    let rows = Signal::new(vec![1_u32, 2]);
    let views = Rc::new(Cell::new(0_u32));
    let v = Rc::clone(&views);
    let mut s = scenario(move || {
        let v = Rc::clone(&v);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let v = Rc::clone(&v);
                    leaving(div()).child(each(
                        move || rows.get(),
                        |r| *r,
                        move |row| {
                            bump(&v);
                            div().width(100.0).height(20.0).child(text(format!("n{}", row.key())))
                        },
                    ))
                },
            ))
            .into_element()
    });
    assert_eq!(views.get(), 2);
    act(&mut s, "close", || open.set(false));
    act(&mut s, "write the inner source while it leaves", || {
        rows.set(vec![1, 2, 3])
    });
    assert!(shows(&s, "n1") && shows(&s, "n2") && !shows(&s, "n3"), "frozen inside");
    assert_eq!(views.get(), 2, "no inner commit while frozen");
    act(&mut s, "reopen", || open.set(true));
    assert!(shows(&s, "n3"), "thawed: the inner list commits once");
    assert_eq!(views.get(), 3, "only 3 mounted");
}

// --- Class 8: identity across change. ---

/// A key back while it leaves is the same row; back after its exit ended,
/// a new one.
fn a_key_back_after_its_exit_ended_is_a_new_row() {
    let which = Signal::new(1_u32);
    let views = Rc::new(Cell::new(0_u32));
    let v = Rc::clone(&views);
    let mut s = scenario(move || {
        let v = Rc::clone(&v);
        div()
            .child(dynamic_view(
                move || which.get(),
                move |k: &u32| {
                    bump(&v);
                    leaving(div()).width(100.0).height(20.0).child(text(format!("v{k}")))
                },
            ))
            .into_element()
    });
    let before = presence_stats();
    act(&mut s, "2", || which.set(2));
    act(&mut s, "back to 1 while it leaves", || which.set(1));
    assert_eq!(views.get(), 2, "1 revived");
    assert_eq!(presence_stats().revives.saturating_sub(before.revives), 1);
    act(&mut s, "2 again", || which.set(2));
    wait(&mut s, ms(400));
    s.settle().expect("settled");
    assert!(!shows(&s, "v1"));
    act(&mut s, "1 after its exit ended", || which.set(1));
    assert_eq!(views.get(), 3, "2 revived, 1 mounted anew");
}

// --- Class 13: growth per frame. ---

/// Leaving and ending over and over leaves nothing behind: no exit, no
/// pending end.
fn leaving_over_and_over_leaves_nothing_behind() {
    let open = Signal::new(true);
    let mut s = scenario(move || {
        div()
            .child(show(
                move || open.get(),
                || leaving(div()).width(100.0).height(20.0).child(text("x")),
            ))
            .into_element()
    });
    for _ in 0..20 {
        act(&mut s, "close", || open.set(false));
        act(&mut s, "open", || open.set(true));
    }
    act(&mut s, "close", || open.set(false));
    wait(&mut s, ms(400));
    s.settle().expect("settled");
    assert_eq!(due_len(), 0, "every pending end drained");
    assert!(!shows(&s, "x"));
}

const CLASS_TESTS: [(&str, fn()); 8] = [
    (
        "1 panic part-way",
        a_cleanup_panic_as_exits_end_tears_every_row_down_once,
    ),
    (
        "2 re-entry (source write)",
        a_cleanup_that_writes_the_source_as_its_exit_ends,
    ),
    ("2 re-entry (callback)", a_leaving_rows_callback_answers_none),
    ("3 disposal", a_leaving_rows_effect_waits_and_ends_with_it),
    ("4 order", exits_ending_together_tear_down_in_the_nodes_order),
    ("7 nesting", a_branch_holding_a_list_leaves_and_comes_back_whole),
    ("8 identity", a_key_back_after_its_exit_ended_is_a_new_row),
    ("13 growth", leaving_over_and_over_leaves_nothing_behind),
];

#[cfg(debug_assertions)]
#[test]
fn every_failure_class_holds() {
    for (class, test) in CLASS_TESTS {
        if let Some(said) = fails(test) {
            panic!("class {class}: {said}");
        }
    }
}

/// The red run: on the tree before K4d (rows torn down at once), every
/// class test but the growth one fails (with no exit nothing grows).
#[cfg(debug_assertions)]
#[test]
fn every_class_test_fails_on_the_tree_before_k4d() {
    for (class, test) in CLASS_TESTS {
        let said = fails(|| with_fault(Some(Suppress::NoLeave), test));
        if class.starts_with("13") {
            continue;
        }
        assert!(said.is_some(), "class {class} passes without K4d");
    }
}

// --- Class 11: the referee catches a broken commit. ---

/// A returning key mounted anew (its exit left playing), and an ended
/// exit dropped from the records with its row left mounted: each fails the
/// cold check by the referee, and passes with the break reverted.
#[cfg(debug_assertions)]
#[test]
fn the_referee_catches_a_missed_revival_and_a_dropped_exit() {
    let cases: [(Suppress, &str); 4] = [
        (Suppress::Revive, "came back and was not revived"),
        (Suppress::DropExit, "not in the node's rows"),
        // K4d r1, E: placed by the referee's own record of the order.
        (Suppress::Misplace, "where it left it stood before"),
        (Suppress::NoLeave, "torn down at once"),
    ];
    for (fault, said_part) in cases {
        for faulty in [false, true] {
            let run = || {
                let which = Signal::new(1_u32);
                let mut s = scenario(move || {
                    div()
                        .child(dynamic_view(
                            move || which.get(),
                            |k: &u32| leaving(div()).width(100.0).height(20.0).child(text(format!("v{k}"))),
                        ))
                        .into_element()
                });
                with_fault(faulty.then_some(fault), || {
                    act(&mut s, "2", || which.set(2));
                    match fault {
                        Suppress::Revive => act(&mut s, "back to 1", || which.set(1)),
                        Suppress::DropExit => {
                            wait(&mut s, ms(400));
                            s.settle().expect("settled");
                        }
                        _ => act(&mut s, "3", || which.set(3)),
                    }
                });
                act(&mut s, "a frame after", || {});
            };
            match (faulty, fails(run)) {
                (false, None) => {}
                (true, Some(said)) => assert!(said.contains(said_part), "{fault:?}: {said}"),
                (f, r) => panic!("{fault:?}, faulty {f}: {r:?}"),
            }
        }
    }
}

/// K4d r1, B (class 15): work held for a leaving row is dropped with it
/// as its exit ends, never run.
#[test]
fn held_work_is_dropped_with_its_row() {
    let open = Signal::new(true);
    let got = Rc::new(Cell::new(0_u32));
    let port: Rc<Cell<Option<crate::Port<u32>>>> = Rc::default();
    let (g, p) = (Rc::clone(&got), Rc::clone(&port));
    let mut s = scenario(move || {
        let (g, p) = (Rc::clone(&g), Rc::clone(&p));
        div()
            .child(show(
                move || open.get(),
                move || {
                    let g = Rc::clone(&g);
                    p.set(Some(crate::port(move |_: u32| bump(&g))));
                    leaving(div()).width(100.0).height(20.0).child(text("p"))
                },
            ))
            .into_element()
    });
    act(&mut s, "close", || open.set(false));
    let post = |v: u32| port.get().expect("made").post(v);
    post(1);
    post(2);
    assert_eq!(crate::component::held_work(), 2, "held while it leaves");
    wait(&mut s, ms(400));
    assert!(!shows(&s, "p"), "torn down");
    assert_eq!(crate::component::held_work(), 0, "dropped with it");
    assert_eq!(got.get(), 0, "never delivered");
}

/// K4d r1, F: a list with none leaving pays nothing for exits as it
/// commits: its order is merged into the buffer it keeps, with no list of
/// its rows made first.
#[test]
fn a_list_with_no_exits_merges_without_allocating() {
    assert_eq!(super::super::control::merge_allocations(1_000), 0);
}
