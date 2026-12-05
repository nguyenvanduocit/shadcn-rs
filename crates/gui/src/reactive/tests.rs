//! The reactive core's guarantees (ADR-0012): the alien-signals spec cases
//! (`references/alien-signals/tests`), one test per invariant, the API, and a
//! seeded comparison with a graph that recomputes everything.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;

type Log = Rc<RefCell<Vec<String>>>;

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn push(log: &Log, s: &str) {
    log.borrow_mut().push(s.to_owned());
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

fn counter() -> Rc<Cell<u32>> {
    Rc::new(Cell::new(0))
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

// ── alien-signals: effect.spec.ts ────────────────────────────────────────

#[test]
fn cleanup_order_on_outer_rerun_inner_before_outer_before_new_run() {
    let log = log();
    let a = Signal::new(0_i32);
    let l = Rc::clone(&log);
    Effect::new(move || {
        a.get();
        push(&l, "outer:run");
        let li = Rc::clone(&l);
        Effect::new(move || {
            push(&li, "inner:run");
            let lc = Rc::clone(&li);
            on_cleanup(move || push(&lc, "inner:cleanup"));
        });
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    assert_eq!(take(&log), ["outer:run", "inner:run"]);
    a.set(1);
    assert_eq!(take(&log), ["inner:cleanup", "outer:cleanup", "outer:run", "inner:run"]);
}

#[test]
fn cleanup_order_on_dispose_inner_before_outer() {
    let log = log();
    let l = Rc::clone(&log);
    let e = Effect::new(move || {
        push(&l, "outer:run");
        let li = Rc::clone(&l);
        Effect::new(move || {
            push(&li, "inner:run");
            let lc = Rc::clone(&li);
            on_cleanup(move || push(&lc, "inner:cleanup"));
        });
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    take(&log);
    e.dispose();
    assert_eq!(take(&log), ["inner:cleanup", "outer:cleanup"]);
}

fn three_children(l: &Log) {
    for name in ["inner1", "inner2", "inner3"] {
        let li = Rc::clone(l);
        Effect::new(move || {
            let lc = Rc::clone(&li);
            on_cleanup(move || push(&lc, &format!("{name}:cleanup")));
        });
    }
}

#[test]
fn sibling_cleanup_on_dispose_is_last_made_first() {
    let log = log();
    let l = Rc::clone(&log);
    let e = Effect::new(move || {
        three_children(&l);
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    e.dispose();
    assert_eq!(
        take(&log),
        ["inner3:cleanup", "inner2:cleanup", "inner1:cleanup", "outer:cleanup"]
    );
}

#[test]
fn sibling_cleanup_on_outer_rerun_is_last_made_first() {
    let log = log();
    let a = Signal::new(0_i32);
    let l = Rc::clone(&log);
    Effect::new(move || {
        a.get();
        three_children(&l);
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    take(&log);
    a.set(1);
    assert_eq!(
        take(&log)[..4],
        ["inner3:cleanup", "inner2:cleanup", "inner1:cleanup", "outer:cleanup"]
    );
}

#[test]
fn three_levels_dispose_deepest_first() {
    let log = log();
    let l = Rc::clone(&log);
    let e = Effect::new(move || {
        let lc = Rc::clone(&l);
        Effect::new(move || {
            let lg = Rc::clone(&lc);
            Effect::new(move || {
                let lg2 = Rc::clone(&lg);
                on_cleanup(move || push(&lg2, "grandchild:cleanup"));
            });
            let lc2 = Rc::clone(&lc);
            on_cleanup(move || push(&lc2, "child:cleanup"));
        });
        let lo = Rc::clone(&l);
        on_cleanup(move || push(&lo, "outer:cleanup"));
    });
    e.dispose();
    assert_eq!(take(&log), ["grandchild:cleanup", "child:cleanup", "outer:cleanup"]);
}

#[test]
fn an_unwatched_computed_disposes_its_effects_last_made_first() {
    let log = log();
    let l = Rc::clone(&log);
    let c = Computed::new(move || {
        for name in ["e1", "e2", "e3"] {
            let li = Rc::clone(&l);
            Effect::new(move || {
                let lc = Rc::clone(&li);
                on_cleanup(move || push(&lc, name));
            });
        }
        0
    });
    let e = Effect::new(move || {
        c.get();
    });
    take(&log);
    e.dispose();
    assert_eq!(take(&log), ["e3", "e2", "e1"]);
}

#[test]
fn a_computed_disposes_the_effects_of_its_last_run_before_it_runs_again() {
    let log = log();
    let a = Signal::new(0_i32);
    let l = Rc::clone(&log);
    let c = Computed::new(move || {
        push(&l, "computed:eval");
        let li = Rc::clone(&l);
        Effect::new(move || {
            push(&li, "inner:run");
            let lc = Rc::clone(&li);
            on_cleanup(move || push(&lc, "inner:cleanup"));
        });
        a.get()
    });
    Effect::new(move || {
        c.get();
    });
    take(&log);
    a.set(1);
    assert_eq!(take(&log), ["inner:cleanup", "computed:eval", "inner:run"]);
}

#[test]
fn cleanup_order_holds_after_an_inner_only_rerun() {
    let log = log();
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    let l = Rc::clone(&log);
    Effect::new(move || {
        a.get();
        push(&l, "outer:run");
        let li = Rc::clone(&l);
        Effect::new(move || {
            b.get();
            push(&li, "inner:run");
            let lc = Rc::clone(&li);
            on_cleanup(move || push(&lc, "inner:cleanup"));
        });
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    b.set(1);
    take(&log);
    a.set(1);
    assert_eq!(take(&log), ["inner:cleanup", "outer:cleanup", "outer:run", "inner:run"]);
}

/// alien-signals issue #115.
#[test]
fn an_outer_effect_keeps_its_own_dep_after_the_inner_reruns() {
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    let (outer, inner) = (counter(), counter());
    let (o, i) = (Rc::clone(&outer), Rc::clone(&inner));
    Effect::new(move || {
        a.get();
        bump(&o);
        let i = Rc::clone(&i);
        Effect::new(move || {
            b.get();
            bump(&i);
        });
    });
    assert_eq!((outer.get(), inner.get()), (1, 1));
    b.set(1);
    assert_eq!(outer.get(), 1);
    assert!(inner.get() >= 2);
    a.set(1);
    assert_eq!(outer.get(), 2);
}

// ── alien-signals: effectScope.spec.ts ───────────────────────────────────

#[test]
fn a_scope_disposes_its_effects_last_made_first_deepest_first() {
    let log = log();
    let scope = Scope::new();
    scope.run(|| {
        three_children(&log);
        let l = Rc::clone(&log);
        Effect::new(move || {
            let lg = Rc::clone(&l);
            Effect::new(move || {
                let lg2 = Rc::clone(&lg);
                on_cleanup(move || push(&lg2, "grandchild:cleanup"));
            });
            let lc = Rc::clone(&l);
            on_cleanup(move || push(&lc, "child:cleanup"));
        });
    });
    scope.dispose();
    assert_eq!(
        take(&log),
        [
            "grandchild:cleanup",
            "child:cleanup",
            "inner3:cleanup",
            "inner2:cleanup",
            "inner1:cleanup"
        ]
    );
}

#[test]
fn a_scope_inside_an_effect_is_disposed_before_the_effect_reruns() {
    let log = log();
    let a = Signal::new(0_i32);
    let l = Rc::clone(&log);
    Effect::new(move || {
        a.get();
        push(&l, "outer:run");
        let li = Rc::clone(&l);
        Scope::new().run(move || {
            Effect::new(move || {
                push(&li, "inner:run");
                let lc = Rc::clone(&li);
                on_cleanup(move || push(&lc, "inner:cleanup"));
            });
        });
        let lc = Rc::clone(&l);
        on_cleanup(move || push(&lc, "outer:cleanup"));
    });
    take(&log);
    a.set(1);
    assert_eq!(take(&log), ["inner:cleanup", "outer:cleanup", "outer:run", "inner:run"]);
}

// ── alien-signals: trigger.spec.ts ───────────────────────────────────────

type Shared = Rc<RefCell<Vec<i32>>>;

#[test]
fn trigger_with_no_dependencies_does_nothing() {
    trigger(|| {});
    assert_eq!(graph(), Graph::default());
}

#[test]
fn trigger_updates_a_computed_over_a_value_changed_in_place() {
    let arr: Signal<Shared> = Signal::new(Rc::default());
    let length = Computed::new(move || arr.with(|a| a.borrow().len()));
    assert_eq!(length.get(), 0);
    arr.with_untracked(|a| a.borrow_mut().push(1));
    trigger(|| {
        arr.with(|_| ());
    });
    assert_eq!(length.get(), 1);
}

#[test]
fn trigger_updates_what_depends_on_the_second_source() {
    let src1: Signal<Shared> = Signal::new(Rc::default());
    let src2: Signal<Shared> = Signal::new(Rc::default());
    let length = Computed::new(move || src2.with(|a| a.borrow().len()));
    assert_eq!(length.get(), 0);
    src2.with_untracked(|a| a.borrow_mut().push(1));
    trigger(|| {
        src1.with(|_| ());
        src2.with(|_| ());
    });
    assert_eq!(length.get(), 1);
}

#[test]
fn trigger_runs_an_effect_once_for_two_sources() {
    let src1: Signal<Shared> = Signal::new(Rc::default());
    let src2: Signal<Shared> = Signal::new(Rc::default());
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        src1.with(|_| ());
        src2.with(|_| ());
    });
    assert_eq!(runs.get(), 1);
    trigger(|| {
        src1.with(|_| ());
        src2.with(|_| ());
    });
    assert_eq!(runs.get(), 2);
}

#[test]
fn trigger_does_not_notify_its_own_temporary_reader() {
    let src1: Signal<Shared> = Signal::new(Rc::default());
    let src2 = Computed::new(move || src1.with(|a| a.borrow().len()));
    Effect::new(move || {
        src1.with(|_| ());
        src2.get();
    });
    trigger(|| {
        src1.with(|_| ());
        src2.get();
    });
    assert_eq!(graph().scopes, 0, "the temporary reader is gone");
}

#[test]
fn trigger_allows_writing_a_signal_after_reading_it_and_reruns_once() {
    let src1 = Signal::new(1_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        src1.get();
    });
    assert_eq!(runs.get(), 1);
    trigger(|| {
        let v = src1.get();
        src1.set(v.saturating_add(1));
    });
    assert_eq!(runs.get(), 2);
    assert_eq!(src1.get(), 2);
}

// ── The six bugs of the old runtime (research, section 2) ────────────────

#[test]
fn bug_1_a_computed_read_inside_a_batch_is_fresh() {
    let s = Signal::new(1_i32);
    let c = Computed::new(move || s.get().saturating_mul(10));
    assert_eq!(c.get(), 10);
    let read = batch(|| {
        s.set(2);
        c.get()
    });
    assert_eq!(read, 20);
}

#[test]
fn bug_2_an_effect_on_a_signal_and_its_computed_runs_once_with_both_new() {
    let s = Signal::new(1_i32);
    let c = Computed::new(move || s.get().saturating_mul(10));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let l = Rc::clone(&seen);
    Effect::new(move || l.borrow_mut().push((s.get(), c.get())));
    s.set(2);
    assert_eq!(*seen.borrow(), [(1, 10), (2, 20)]);
}

#[test]
fn bug_3_an_unchanged_computed_stops_the_update() {
    let s = Signal::new(1_i32);
    let parity = Computed::new(move || s.get() % 2);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        parity.get();
        bump(&r);
    });
    s.set(3);
    assert_eq!(runs.get(), 1);
}

#[test]
fn bug_4_an_equal_write_triggers_nothing() {
    let s = Signal::new(1_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        s.get();
        bump(&r);
    });
    s.set(1);
    assert_eq!(runs.get(), 1);
}

#[test]
fn bug_5_an_effect_writing_what_it_reads_runs_once() {
    let s = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        let v = s.get();
        s.set(v.saturating_add(1));
    });
    assert_eq!(runs.get(), 1);
}

#[test]
fn bug_6_an_effect_woken_by_another_runs_after_it_ends() {
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    let log = log();
    let l = Rc::clone(&log);
    Effect::new(move || {
        let v = a.get();
        push(&l, "e1 start");
        b.set(v);
        push(&l, "e1 end");
    });
    let l = Rc::clone(&log);
    Effect::new(move || {
        b.get();
        push(&l, "e2");
    });
    take(&log);
    a.set(1);
    assert_eq!(take(&log), ["e1 start", "e1 end", "e2"]);
}

// ── Invariant 1: glitch-free; a diamond runs once ────────────────────────

#[test]
fn a_diamond_runs_its_effect_once_and_never_sees_mixed_values() {
    let a = Signal::new(1_i32);
    let b = Computed::new(move || a.get().saturating_mul(2));
    let c = Computed::new(move || a.get().saturating_mul(3));
    let d = Computed::new(move || (b.get(), c.get()));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || s.borrow_mut().push(d.get()));
    a.set(2);
    a.set(5);
    assert_eq!(*seen.borrow(), [(2, 3), (4, 6), (10, 15)]);
}

#[test]
fn an_effect_reading_a_signal_and_its_computed_sees_them_agree() {
    let a = Signal::new(1_i32);
    let double = Computed::new(move || a.get().saturating_mul(2));
    let bad = counter();
    let runs = counter();
    let (b, r) = (Rc::clone(&bad), Rc::clone(&runs));
    Effect::new(move || {
        bump(&r);
        if double.get() != a.get().saturating_mul(2) {
            bump(&b);
        }
    });
    for v in 2..20 {
        a.set(v);
    }
    assert_eq!(bad.get(), 0);
    assert_eq!(runs.get(), 19);
}

// ── Invariant 2: fresh reads inside batch ────────────────────────────────

#[test]
fn reads_inside_a_batch_are_fresh_and_effects_run_once_after() {
    let a = Signal::new(1_i32);
    let b = Signal::new(1_i32);
    let sum = Computed::new(move || a.get().saturating_add(b.get()));
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        sum.get();
        bump(&r);
    });
    let inside = batch(|| {
        a.set(10);
        let first = sum.get();
        b.set(20);
        (first, sum.get(), runs.get())
    });
    assert_eq!(inside, (11, 30, 1), "fresh inside, no effect run yet");
    assert_eq!(runs.get(), 2, "one run after the batch");
}

// ── Invariant 3: equality cutoff ─────────────────────────────────────────

#[test]
fn an_equal_write_wakes_nothing() {
    let a = Signal::new(1_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    a.set(1);
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_value_written_and_written_back_in_a_batch_wakes_nothing() {
    let a = Signal::new(1_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    batch(|| {
        a.set(2);
        a.set(1);
    });
    assert_eq!(runs.get(), 1, "found by the seeded comparison: seed 4, step 12");
    batch(|| {
        a.set(2);
        a.set(3);
    });
    assert_eq!(runs.get(), 2);
}

#[test]
fn a_computed_that_recomputes_an_equal_value_stops_the_update() {
    let a = Signal::new(1_i32);
    let parity = Computed::new(move || a.get() % 2);
    let evals = counter();
    let runs = counter();
    let (e, r) = (Rc::clone(&evals), Rc::clone(&runs));
    let after = Computed::new(move || {
        bump(&e);
        parity.get()
    });
    Effect::new(move || {
        after.get();
        bump(&r);
    });
    a.set(3);
    assert_eq!(
        (evals.get(), runs.get()),
        (1, 1),
        "parity unchanged: nothing below it ran"
    );
    a.set(4);
    assert_eq!((evals.get(), runs.get()), (2, 2));
}

#[test]
fn update_and_trigger_always_notify() {
    let a = Signal::new(vec![1]);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.with(Vec::len);
        bump(&r);
    });
    a.update(|v| v.push(2));
    a.trigger();
    assert_eq!(runs.get(), 3);
    assert_eq!(a.get(), [1, 2]);
}

/// Found by ephyra `reactive_graph` (issue 435): a trigger made while the
/// signal had no reader stayed pending in the signal and woke a batch that
/// later wrote a value and wrote it back.
#[test]
fn a_trigger_with_no_reader_does_not_wake_a_later_written_back_batch() {
    let a = Signal::new(0_i32);
    a.trigger();
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    assert_eq!(runs.get(), 1);
    batch(|| {
        a.set(1);
        a.set(0);
    });
    assert_eq!(runs.get(), 1, "the batch wrote 0 back: nothing changed");
}

/// The same with the reader subscribed first: the trigger runs it, and
/// that ends the trigger; a written-back batch after it runs nothing. So
/// for `update` and `replace`, which change readers whatever they write.
#[test]
fn a_forced_write_that_woke_its_reader_does_not_wake_a_later_written_back_batch() {
    for force in 0..3 {
        let a = Signal::new(0_i32);
        let runs = counter();
        let r = Rc::clone(&runs);
        Effect::new(move || {
            a.get();
            bump(&r);
        });
        match force {
            0 => a.trigger(),
            1 => a.update(|_| {}),
            _ => a.replace(0),
        }
        assert_eq!(runs.get(), 2, "force {force} runs the effect");
        batch(|| {
            a.set(1);
            a.set(0);
        });
        assert_eq!(runs.get(), 2, "force {force}: the batch wrote 0 back");
    }
}

/// A forced write still runs its readers when a batch around it also
/// writes the value and writes it back; and through a computed, only if
/// the computed's value changed.
#[test]
fn a_trigger_in_a_written_back_batch_still_runs_its_readers_once() {
    let a = Signal::new(0_i32);
    let parity = Computed::new(move || a.get() % 2);
    let (runs, through) = (counter(), counter());
    let (r, t) = (Rc::clone(&runs), Rc::clone(&through));
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    Effect::new(move || {
        parity.get();
        bump(&t);
    });
    batch(|| {
        a.set(1);
        a.trigger();
        a.set(0);
    });
    assert_eq!((runs.get(), through.get()), (2, 1));
    batch(|| {
        a.set(1);
        a.set(0);
    });
    assert_eq!((runs.get(), through.get()), (2, 1), "nothing is left pending");
}

// ── Invariant 4: no self-recursion, no nested flush, a recursion limit ───

#[test]
fn an_effect_writing_what_it_read_does_not_rerun_itself() {
    let a = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        let v = a.get();
        if v < 5 {
            a.set(v.saturating_add(1));
        }
    });
    assert_eq!(runs.get(), 1);
    assert_eq!(a.get_untracked(), 1);
}

#[test]
fn effects_woken_inside_a_flush_run_in_the_same_flush_not_nested() {
    let a = Signal::new(0_i32);
    let b = Signal::new(0_i32);
    let log = log();
    let l = Rc::clone(&log);
    Effect::new(move || {
        let v = a.get();
        push(&l, "first:start");
        b.set(v);
        push(&l, "first:end");
    });
    let l = Rc::clone(&log);
    Effect::new(move || {
        b.get();
        push(&l, "second");
    });
    take(&log);
    a.set(1);
    assert_eq!(take(&log), ["first:start", "first:end", "second"]);
}

#[test]
fn two_effects_feeding_each_other_stop_at_the_recursion_limit() {
    let x = Signal::new(0_u32);
    let y = Signal::new(0_u32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        y.set(x.get().saturating_add(1));
    });
    Effect::new(move || x.set(y.get().saturating_add(1)));
    x.set(1000);
    assert!(runs.get() <= 103, "stopped: {}", runs.get());
    // The graph still works afterwards.
    let seen = counter();
    let s = Rc::clone(&seen);
    let z = Signal::new(0_i32);
    Effect::new(move || {
        z.get();
        bump(&s);
    });
    z.set(1);
    assert_eq!(seen.get(), 2);
}

// ── Invariant 5: an owner before what it owns; siblings in order ─────────

#[test]
fn an_owner_runs_before_its_children_and_siblings_in_subscription_order() {
    let a = Signal::new(0_i32);
    let log = log();
    let l = Rc::clone(&log);
    Effect::new(move || {
        a.get();
        push(&l, "parent");
        for name in ["child1", "child2"] {
            let lc = Rc::clone(&l);
            Effect::new(move || {
                a.get();
                push(&lc, name);
            });
        }
    });
    for name in ["sibling1", "sibling2"] {
        let l = Rc::clone(&log);
        Effect::new(move || {
            a.get();
            push(&l, name);
        });
    }
    take(&log);
    a.set(1);
    // The parent re-runs and makes its children anew; the old children were
    // disposed first and do not run.
    assert_eq!(take(&log), ["parent", "child1", "child2", "sibling1", "sibling2"]);
}

// ── Invariant 6: panic safety ────────────────────────────────────────────

#[test]
fn a_panicking_effect_leaves_the_runtime_consistent() {
    let a = Signal::new(0_i32);
    let other = counter();
    let o = Rc::clone(&other);
    Effect::new(move || {
        assert!(a.get() != 1, "boom");
    });
    Effect::new(move || {
        a.get();
        bump(&o);
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.set(1)));
    assert!(result.is_err(), "the panic is raised again after the flush");
    assert_eq!(other.get(), 2, "the effect after the panicking one still ran for 1");
    // Nothing is left half-run: the next write runs both effects.
    a.set(2);
    assert_eq!(other.get(), 3);
    let tracked = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        tracked.get();
        bump(&r);
    });
    tracked.set(1);
    assert_eq!(runs.get(), 2);
}

#[test]
fn a_panicking_computed_computes_again_when_read() {
    let a = Signal::new(0_i32);
    let c = Computed::new(move || {
        let v = a.get();
        assert!(v != 1, "boom");
        v.saturating_mul(10)
    });
    assert_eq!(c.get(), 0);
    a.set(1);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.get())).is_err());
    a.set(2);
    assert_eq!(c.get(), 20);
}

fn caught<R>(f: impl FnOnce() -> R) -> Option<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

/// Failure class 1, found by ephyra (issue 434): the second read of a
/// computed whose first read panicked answered its value from before the
/// write.
#[test]
fn a_computed_read_again_after_its_panic_computes_again() {
    let a = Signal::new(0_i32);
    let evals = counter();
    let e = Rc::clone(&evals);
    let c = Computed::new(move || {
        bump(&e);
        let v = a.get();
        assert!(v != 1, "boom");
        v.saturating_mul(10)
    });
    assert_eq!(c.get(), 0);
    a.set(1);
    assert_eq!(caught(|| c.get()), None, "the first read panics");
    assert_eq!(caught(|| c.get()), None, "a is still 1: the second read panics too");
    assert_eq!(evals.get(), 3);
    a.set(2);
    assert_eq!(c.get(), 20);
    assert_eq!(c.get(), 20);
    assert_eq!(evals.get(), 4, "once it computed, it is cached again");
}

/// The same, the panic raised inside an effect's run (ephyra's shrunk case).
#[test]
fn a_computed_that_panicked_in_an_effect_computes_again_when_read() {
    let s = Signal::new(0_i64);
    let c = Computed::new(move || {
        let v = s.get().wrapping_add(s.get()).rem_euclid(6);
        assert!(v != 4, "boom");
        v
    });
    assert_eq!(c.get(), 0);
    Effect::new(move || {
        if s.get().rem_euclid(2) == 1 {
            c.get();
        }
    });
    assert_eq!(
        caught(|| s.set(5)),
        None,
        "the effect's panic is raised after the flush"
    );
    assert_eq!(caught(|| c.get()), None, "c is (5 + 5) % 6 = 4, which panics");
    s.set(4);
    assert_eq!(c.get(), 2);
}

/// An effect whose check of a computed panicked (the computed panicked
/// while the flush asked whether the effect must run) still follows that
/// computed: the next change that lets it compute runs the effect. Through
/// one computed and through two.
#[test]
fn an_effect_whose_check_panicked_runs_on_the_next_change() {
    for deep in [false, true] {
        let x = Signal::new(0_i32);
        let c = Computed::new(move || {
            let v = x.get();
            assert!(v != 1, "boom");
            v.saturating_mul(10)
        });
        let d = Computed::new(move || c.get().saturating_add(1));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = Rc::clone(&seen);
        Effect::new(move || {
            let v = if deep { d.get() } else { c.get() };
            s.borrow_mut().push(v);
        });
        assert_eq!(caught(|| x.set(1)), None, "deep {deep}: the check panics");
        x.set(2);
        let want = if deep { vec![1, 21] } else { vec![0, 20] };
        assert_eq!(*seen.borrow(), want, "deep {deep}");
        x.set(3);
        let want = if deep { vec![1, 21, 31] } else { vec![0, 20, 30] };
        assert_eq!(*seen.borrow(), want, "deep {deep}");
    }
}

/// A reader whose read of a computed panicked (and caught the panic) still
/// follows the computed: what the computed read changing runs it again
/// (Vue 3.6's `ComputedRefImpl.value` links in its `catch`).
#[test]
fn a_reader_that_caught_a_computeds_panic_follows_the_computed() {
    let x = Signal::new(1_i32);
    let c = Computed::new(move || {
        let v = x.get();
        assert!(v != 1, "boom");
        v.saturating_mul(10)
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || {
        let v = caught(|| c.get());
        s.borrow_mut().push(v);
    });
    assert_eq!(*seen.borrow(), [None]);
    x.set(2);
    assert_eq!(*seen.borrow(), [None, Some(20)]);
}

/// Found by ephyra `reactive_graph` (seed 33) once the stale reads were
/// fixed: mirrors (effects that copy a signal into another) leave a
/// computed panicking for a moment within one flush, while an effect reads
/// it; the effect must still run once the flush settles the mirrors.
#[test]
fn an_effect_that_panicked_mid_flush_runs_once_the_flush_settles() {
    let s0 = Signal::new(0_i64);
    let s5 = Signal::new(0_i64);
    let mirror = |src: Signal<i64>, add: i64| {
        let m = Signal::new(0_i64);
        Effect::new(move || m.set(src.get().wrapping_add(add).rem_euclid(10)));
        m
    };
    let m1 = mirror(s0, 2);
    let m3 = mirror(m1, 0);
    let _m4 = mirror(s0, 0);
    let m7 = mirror(m3, 7);
    let _m8 = mirror(s0, 0);
    // c9 reads m7, then s0; it panics on 2.
    let c9 = Computed::new(move || {
        let first = m7.get();
        let v = first.wrapping_add(s0.get()).rem_euclid(5);
        assert!(v != 2, "boom");
        v
    });
    let c11 = Computed::new(move || {
        let first = c9.get();
        first.wrapping_add(s0.get()).rem_euclid(3)
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || {
        let first = s5.get();
        let second = if first % 2 == 0 { s0.get() } else { c11.get() };
        s.borrow_mut().push(first.wrapping_add(second).rem_euclid(3));
    });
    batch(|| {
        s0.set(7);
        s0.get();
    });
    assert_eq!(seen.borrow().last(), Some(&1));
    assert_eq!((m7.get(), c9.get(), c11.get()), (6, 3, 1));
    let _raised = caught(|| {
        batch(|| {
            s5.set(5);
            s0.set(6);
        });
    });
    assert_eq!((m7.get(), c9.get(), c11.get()), (5, 1, 1));
    assert_eq!(seen.borrow().last(), Some(&0), "{:?}", seen.borrow());
}

/// EPHYRA-FIX r2, decision A (Codex): a computed that panics while a check
/// asks whether its reader must run does not decide anything there. The
/// reader runs, and a reader that catches the panic decides: the writer
/// sees no panic.
#[test]
fn a_panic_caught_by_a_computed_reader_does_not_reach_the_writer() {
    let s = Signal::new(0_i32);
    let inner = Computed::new(move || {
        let n = s.get();
        assert_ne!(n, 1);
        n
    });
    let outer = Computed::new(move || caught(|| inner.get()).unwrap_or(-1));
    let seen = Rc::new(Cell::new(10));
    let output = Rc::clone(&seen);
    let _e = Effect::new(move || output.set(outer.get()));
    let write = caught(|| s.set(1));
    assert_eq!((write.is_some(), seen.get()), (true, -1));
    s.set(2);
    assert_eq!(seen.get(), 2);
}

/// The same with the effect catching the panic itself (Claude).
#[test]
fn a_panic_caught_by_an_effect_does_not_reach_the_writer() {
    let x = Signal::new(2_i32);
    let c = Computed::new(move || {
        let v = x.get();
        assert!(v != 1, "boom");
        v.saturating_mul(10)
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || {
        let v = caught(|| c.get());
        s.borrow_mut().push(v);
    });
    let write = caught(|| x.set(1));
    assert!(write.is_some(), "the effect caught the panic");
    assert_eq!(*seen.borrow(), [Some(20), None]);
    x.set(3);
    assert_eq!(*seen.borrow(), [Some(20), None, Some(30)]);
}

/// EPHYRA-FIX r2, decision B: a read of a disposed computed that panics
/// inside `catch_unwind` follows nothing, not the node that takes its slot.
#[test]
fn a_disposed_computed_read_in_a_catch_follows_nothing() {
    for variant in 0..2 {
        let scope = Scope::new();
        let c = scope.run(|| Computed::new(|| 1_i32));
        assert_eq!(c.get(), 1);
        scope.dispose();
        let new: Vec<Signal<i32>> = (0..4).map(|_| Signal::new(0)).collect();
        let runs = counter();
        let r = Rc::clone(&runs);
        Effect::new(move || {
            bump(&r);
            assert!(caught(|| c.get()).is_none(), "c is disposed");
        });
        for s in &new {
            if variant == 0 {
                s.set(1);
            } else {
                s.trigger();
            }
        }
        assert_eq!(runs.get(), 1, "variant {variant}: no new node is followed");
    }
}

/// EPHYRA-FIX r2, decision C (Codex): a failed computed that computes again
/// cleanly is a change for every reader that followed it, a clean one that
/// cached its fallback too, and the effects among them run.
#[test]
fn a_failed_computed_that_recovers_changes_its_clean_readers() {
    let first = Rc::new(Cell::new(true));
    let f = Rc::clone(&first);
    let inner = Computed::new(move || {
        assert!(!f.replace(false), "fails once");
        42
    });
    let outer = Computed::new(move || caught(|| inner.get()).unwrap_or(-1));
    assert_eq!(outer.get(), -1);
    assert_eq!(batch(|| inner.get()), 42);
    assert_eq!(outer.get(), 42);
    // And an effect that followed it runs, outside a batch too.
    first.set(true);
    let inner = Computed::new({
        let f = Rc::clone(&first);
        move || {
            assert!(!f.replace(false), "fails once");
            7
        }
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || {
        let v = caught(|| inner.get());
        s.borrow_mut().push(v);
    });
    assert_eq!(inner.get(), 7);
    assert_eq!(*seen.borrow(), [None, Some(7)]);
}

/// EPHYRA-FIX r2, C: the effects a recovery queues run only once the reader
/// that read the recovering computed has linked it. A mirror effect that
/// followed `t` writes `m` while `c` computes; `c` must reach the effect
/// reading it (seeded generator, seed 505 at 3000 graphs). Run inside
/// `fresh`, before the link, the write stopped at `c` and the effect kept
/// `c`'s old value.
#[test]
fn an_effect_queued_by_a_recovery_reaches_the_reader_that_caused_it() {
    let first = Rc::new(Cell::new(true));
    let f = Rc::clone(&first);
    let t = Computed::new(move || {
        assert!(!f.replace(false), "fails once");
        5
    });
    let m = Signal::new(0_i32);
    // Its first run panics with `t`'s: it follows `t`, `m` stays 0.
    let _made = caught(|| Effect::new(move || m.set(t.get() + 1)));
    assert_eq!(m.get_untracked(), 0);
    let c = Computed::new(move || m.get() + t.get());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || s.borrow_mut().push(c.get()));
    assert_eq!(c.get(), 11);
    assert_eq!(
        seen.borrow().last().copied(),
        Some(11),
        "the reader of c saw {:?}",
        seen.borrow()
    );
}

/// EPHYRA-FIX r2, C: a recovery made while a computed computes can change
/// what it read before (`k`, the fallback of `f`, read ahead of `f`). The
/// computed computes again before it is read, so its reader gets the value
/// a full recompute gives and links a node that is up to date (seeded
/// generator, seed 607 at 3000 graphs). Before, the reader kept the mixed
/// value and was never told.
#[test]
fn a_recovery_inside_a_computation_does_not_leave_its_reader_stale() {
    let first = Rc::new(Cell::new(true));
    let fl = Rc::clone(&first);
    let t = Computed::new(move || {
        assert!(!fl.replace(false), "fails once");
        1
    });
    let f = Computed::new(move || t.get());
    let k = Computed::new(move || caught(|| f.get()).unwrap_or(-1));
    assert_eq!(k.get(), -1);
    let r = Computed::new(move || k.get() + f.get());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    Effect::new(move || s.borrow_mut().push(r.get()));
    assert_eq!(*seen.borrow(), [2]);
    assert_eq!(r.get(), 2);
}

/// EPHYRA-FIX r2, C: a turn runs what is queued inside the run of the
/// effect it ran. `b`'s read makes `c` fail, which wakes `a`; the turn runs
/// `a` inside `b`'s run, and `a`'s read computes `c` cleanly again. `b`
/// caught `c`'s panic and follows it, so it runs again once its own run is
/// over (seeded generator, seed 5639 at 10000 graphs). Before, the in-run
/// rule of `propagate` left `b` dirty and unqueued.
#[test]
fn an_effect_whose_caught_panic_recovers_during_its_run_runs_again() {
    let s = Signal::new(0_i32);
    let fails = Rc::new(Cell::new(1_u32));
    let left = Rc::clone(&fails);
    let c = Computed::new(move || {
        let v = s.get();
        if v == 1 && left.get() > 0 {
            left.set(left.get() - 1);
            panic!("seeded app panic");
        }
        v
    });
    // `a` writes what `c` reads after its first read: it is pending, not
    // queued (its own write), until `c` fails.
    let wrote = Cell::new(false);
    let a_seen = Rc::new(RefCell::new(Vec::new()));
    let sa = Rc::clone(&a_seen);
    Effect::new(move || {
        sa.borrow_mut().push(caught(|| c.get()));
        if !wrote.replace(true) {
            s.set(1);
        }
    });
    let b_seen = Rc::new(RefCell::new(Vec::new()));
    let sb = Rc::clone(&b_seen);
    Effect::new(move || sb.borrow_mut().push(caught(|| c.get())));
    assert_eq!(c.get(), 1);
    assert_eq!(*b_seen.borrow(), [None, Some(1)], "a saw {:?}", a_seen.borrow());
    assert_eq!(a_seen.borrow().last().copied(), Some(Some(1)));
}

/// EPHYRA-FIX r2, E: `replace` keeps what the signal held before, as `set`
/// does: a `set` back in the same batch is no change for a reader that
/// checks the signal itself.
#[test]
fn replace_then_set_back_in_a_batch_keeps_the_value_before_both() {
    let a = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    batch(|| {
        a.replace(5);
        a.set(0);
    });
    assert_eq!(runs.get(), 2, "the replace forces its readers");
    batch(|| {
        a.set(1);
        a.set(0);
    });
    assert_eq!(runs.get(), 2);
    assert!(!runtime::with(|rt| runtime::is_dirty(rt, a.node_id().index)), "checked");
}

/// An effect that panicked part-way follows what it read before the panic,
/// and only that; its next run tracks its reads afresh.
#[test]
fn an_effect_that_panicked_follows_exactly_what_it_read() {
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        bump(&r);
        let v = a.get();
        assert!(v != 1, "boom");
        b.get();
    });
    assert_eq!(caught(|| a.set(1)), None);
    assert_eq!(runs.get(), 2);
    b.set(5);
    assert_eq!(runs.get(), 2, "b was not read by the run that panicked");
    a.set(2);
    assert_eq!(runs.get(), 3);
    b.set(6);
    assert_eq!(runs.get(), 4, "the run after the panic read b again");
}

#[test]
fn a_panic_inside_a_batch_keeps_the_queue_for_the_next_write() {
    let a = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        batch(|| {
            a.set(1);
            panic!("boom");
        })
    }));
    assert!(result.is_err());
    a.set(2);
    assert!(runs.get() >= 2);
    assert_eq!(a.get_untracked(), 2);
}

// ── The remaining cases of research §3.6 ─────────────────────────────────

/// Case 7.
#[test]
fn three_effects_on_a_signal_run_in_the_order_made_every_time() {
    let a = Signal::new(0_i32);
    let log = log();
    for name in ["e1", "e2", "e3"] {
        let l = Rc::clone(&log);
        Effect::new(move || {
            a.get();
            push(&l, name);
        });
    }
    for v in 1..=100 {
        take(&log);
        a.set(v);
        assert_eq!(take(&log), ["e1", "e2", "e3"]);
    }
}

/// Case 11.
#[test]
fn reading_a_signal_twice_makes_one_link() {
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    Effect::new(move || {
        a.get();
        b.get();
        a.get();
        b.get();
    });
    assert_eq!(graph().subscriptions, 2);
}

/// Case 13.
#[test]
fn an_effect_disposed_while_queued_is_skipped() {
    let a = Signal::new(0_i32);
    let runs = counter();
    let victim = Rc::new(Cell::new(None::<Effect>));
    let v = Rc::clone(&victim);
    Effect::new(move || {
        a.get();
        if let Some(e) = v.get() {
            e.dispose();
        }
    });
    let r = Rc::clone(&runs);
    victim.set(Some(Effect::new(move || {
        a.get();
        bump(&r);
    })));
    a.set(1);
    assert_eq!(runs.get(), 1, "disposed by the first effect before its turn");
}

/// Case 14.
#[test]
fn an_effect_may_dispose_itself_while_it_runs() {
    let a = Signal::new(0_i32);
    let me = Rc::new(Cell::new(None::<Effect>));
    let runs = counter();
    let (m, r) = (Rc::clone(&me), Rc::clone(&runs));
    me.set(Some(Effect::new(move || {
        bump(&r);
        if a.get() == 1
            && let Some(e) = m.get()
        {
            e.dispose();
        }
    })));
    a.set(1);
    a.set(2);
    assert_eq!(runs.get(), 2);
    assert_eq!(graph().effects, 0);
}

/// Case 15.
#[test]
fn disposing_a_computed_with_readers_unlinks_both_ways() {
    let a = Signal::new(1_i32);
    let c = Computed::new(move || a.get());
    let runs = counter();
    let r = Rc::clone(&runs);
    let e = Effect::new(move || {
        if c.is_alive() {
            c.get();
        }
        bump(&r);
    });
    c.dispose();
    assert_eq!(graph().subscriptions, 0);
    a.set(2);
    assert_eq!(runs.get(), 1, "nothing links the effect to `a` any more");
    e.dispose();
    assert_eq!(
        graph(),
        Graph {
            signals: 1,
            ..Graph::default()
        }
    );
}

/// Case 19.
#[test]
fn a_cleanup_reads_nothing_into_its_effect() {
    let (a, b) = (Signal::new(0_i32), Signal::new(0_i32));
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        a.get();
        bump(&r);
        on_cleanup(move || {
            b.get();
        });
    });
    a.set(1);
    b.set(1);
    assert_eq!(runs.get(), 2, "the cleanup's read of `b` subscribed nothing");
}

/// Case 21.
#[test]
fn untracked_reads_make_no_link() {
    let a = Signal::new(0_i32);
    let c = Computed::new(move || a.get());
    Effect::new(move || {
        a.get_untracked();
        untracked(|| c.get());
        c.get_untracked();
    });
    assert_eq!(graph().subscriptions, 1, "only the computed's own read of `a`");
}

/// Case 22.
#[test]
fn a_computed_reading_itself_is_reported() {
    let me: Rc<Cell<Option<Computed<i32>>>> = Rc::new(Cell::new(None));
    let m = Rc::clone(&me);
    let c = Computed::new(move || m.get().map_or(0, |c| c.get()));
    me.set(Some(c));
    let err = std::panic::catch_unwind(|| c.get()).unwrap_err();
    let message = err.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("itself"), "{message}");
}

/// Case 24.
#[test]
fn no_effect_runs_while_a_value_is_borrowed() {
    let list = Signal::new(vec![1_i32]);
    let len = Signal::new(0_usize);
    let seen = Rc::new(Cell::new(0));
    let s = Rc::clone(&seen);
    Effect::new(move || {
        len.get();
        s.set(list.with(Vec::len));
    });
    list.update(|v| {
        v.push(2);
        len.set(v.len());
    });
    assert_eq!(seen.get(), 2);
    list.with(|v| len.set(v.len().saturating_add(1)));
    assert_eq!(seen.get(), 2);
}

/// Case 25.
#[test]
fn ten_thousand_labelled_signals_are_made_in_linear_time() {
    let scope = Scope::new();
    let time = |n: usize| {
        let start = std::time::Instant::now();
        scope.run(|| {
            for _ in 0..n {
                let _ = Signal::labeled("many", 0_u8);
            }
        });
        start.elapsed()
    };
    let small = time(10_000);
    let large = time(40_000);
    // Quadratic would be 16 times; linear is 4, with room for noise.
    assert!(
        large < small.saturating_mul(10),
        "10k took {small:?}, 40k took {large:?}"
    );
    scope.dispose();
}

/// Case 27, `calendar.rs`: the locale sets the system and the view follows
/// both; one change of locale reaches the view once, with both new.
#[test]
fn a_chain_of_effects_reaches_the_last_once_with_both_new() {
    let locale = Signal::new("en");
    let system = Signal::new("gregory");
    let calls = Rc::new(RefCell::new(Vec::new()));
    Effect::new(move || system.set(if locale.get() == "fa" { "persian" } else { "gregory" }));
    let c = Rc::clone(&calls);
    Effect::new(move || c.borrow_mut().push((locale.get(), system.get())));
    locale.set("fa");
    assert_eq!(*calls.borrow(), [("en", "gregory"), ("fa", "persian")]);
}

// ── Ownership and handles ────────────────────────────────────────────────

#[test]
fn a_scope_owns_what_is_made_in_it() {
    let scope = Scope::new();
    let (s, c) = scope.run(|| {
        let s = Signal::new(1_i32);
        (s, Computed::new(move || s.get()))
    });
    assert_eq!(c.get(), 1);
    let before = graph();
    scope.dispose();
    assert!(!s.is_alive());
    let after = graph();
    assert_eq!(after.signals, before.signals.saturating_sub(1));
    assert_eq!(after.computeds, before.computeds.saturating_sub(1));
    assert_eq!(after.subscriptions, 0);
}

#[test]
fn using_a_disposed_signal_names_where_it_was_made() {
    let scope = Scope::new();
    let s = scope.run(|| Signal::new(1_i32));
    scope.dispose();
    let err = std::panic::catch_unwind(|| s.get()).unwrap_err();
    let message = err.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("disposed"), "{message}");
    assert!(message.contains("reactive/tests.rs"), "{message}");
}

#[test]
fn a_slot_reused_after_dispose_does_not_answer_to_the_old_handle() {
    let old = Scope::new().run(|| Signal::new(1_i32));
    let scope = Scope::new();
    let _ = scope.run(|| Signal::new(2_i32));
    let stale = Signal::new(3_i32);
    let reused = Scope::new();
    reused.run(|| ());
    scope.dispose();
    let fresh = Signal::new(4_i32);
    assert_ne!(fresh, stale);
    assert!(old.is_alive(), "its scope was never disposed");
    assert_eq!(fresh.get(), 4);
}

#[test]
fn signals_made_by_an_effect_are_disposed_when_it_runs_again() {
    let a = Signal::new(0_i32);
    let made = Rc::new(RefCell::new(Vec::new()));
    let m = Rc::clone(&made);
    Effect::new(move || {
        a.get();
        m.borrow_mut().push(Signal::new(0_i32));
    });
    a.set(1);
    let made = made.borrow();
    assert!(!made[0].is_alive());
    assert!(made[1].is_alive());
}

#[test]
fn untracked_reads_subscribe_nothing_but_still_belong_to_the_owner() {
    let a = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    let made = Rc::new(Cell::new(None));
    let m = Rc::clone(&made);
    let e = Effect::new(move || {
        bump(&r);
        untracked(|| {
            a.get();
            m.set(Some(Signal::new(0_i32)));
        });
    });
    a.set(1);
    assert_eq!(runs.get(), 1);
    e.dispose();
    assert!(!made.get().unwrap().is_alive());
}

#[test]
fn detached_state_outlives_the_effect_that_made_it() {
    let a = Signal::new(0_i32);
    let made = Rc::new(Cell::new(None));
    let m = Rc::clone(&made);
    Effect::new(move || {
        a.get();
        if m.get().is_none() {
            m.set(Some(detached(|| Signal::new(7_i32))));
        }
    });
    a.set(1);
    assert_eq!(made.get().unwrap().get(), 7);
}

#[test]
fn watch_passes_new_and_old_and_skips_the_first_value() {
    let a = Signal::new(1_i32);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    watch(move || a.get(), move |new, old| s.borrow_mut().push((*new, *old)));
    a.set(2);
    a.set(2);
    a.set(5);
    assert_eq!(*seen.borrow(), [(2, 1), (5, 2)]);
}

#[test]
fn a_computed_with_no_reader_lets_go_of_its_sources_and_computes_again_when_read() {
    let a = Signal::new(1_i32);
    let evals = counter();
    let e = Rc::clone(&evals);
    let c = Computed::new(move || {
        bump(&e);
        a.get()
    });
    let effect = Effect::new(move || {
        c.get();
    });
    assert_eq!(graph().subscriptions, 2);
    effect.dispose();
    assert_eq!(graph().subscriptions, 0, "unwatched: it let go of `a`");
    a.set(2);
    assert_eq!(evals.get(), 1, "nothing reads it, so it did not compute");
    assert_eq!(c.get(), 2);
    assert_eq!(evals.get(), 2);
}

#[test]
fn an_effect_wakes_only_for_what_its_last_run_read() {
    let gate = Signal::new(true);
    let early = Signal::new(0_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    let effect = Effect::new(move || {
        if gate.get() {
            early.get();
        }
        bump(&r);
    });
    gate.set(false);
    assert_eq!(runs.get(), 2);
    early.set(1);
    assert_eq!(runs.get(), 2, "the last run did not read `early`");
    assert_eq!(graph().subscriptions, 1, "only `gate` holds it");
    effect.dispose();
    assert_eq!(graph().subscriptions, 0, "a disposed effect leaves no subscription");
}

// ── Devtools ─────────────────────────────────────────────────────────────

#[test]
fn trace_names_what_was_written_and_read() {
    let tab = Signal::labeled("tab", 0_i32);
    let other = Signal::new(0_i32);
    start_trace();
    tab.get();
    tab.get();
    other.set(1);
    let trace = take_trace();
    stop_trace();
    assert_eq!(trace.reads.iter().map(ToString::to_string).collect::<Vec<_>>(), ["tab"]);
    assert_eq!(trace.writes.len(), 1);
    assert!(trace.writes.first().is_some_and(|w| w.label.is_none()));
}

#[test]
fn probes_read_and_write_labeled_signals() {
    let count = Signal::labeled("count", 3_i32);
    let runs = counter();
    let r = Rc::clone(&runs);
    Effect::new(move || {
        count.get();
        bump(&r);
    });
    let probe = probes().into_iter().find(|p| p.label == "count").unwrap();
    assert_eq!((probe.value.as_str(), probe.subscribers), ("3", 1));
    write_probe(probe.id, "7").unwrap();
    assert_eq!(count.get(), 7);
    assert_eq!(runs.get(), 2);
    assert!(write_probe(probe.id, "seven").is_err());
    let scope = Scope::new();
    let gone = scope.run(|| Signal::labeled("gone", 1_u8));
    let id = probes().into_iter().find(|p| p.label == "gone").unwrap().id;
    scope.dispose();
    assert!(write_probe(id, "2").is_err());
    assert!(!gone.is_alive());
}

// ── Scale: no recursion in propagate, dirty-check or unwatch ─────────────

/// A chain `depth` computeds deep, built one at a time (so no getter runs
/// inside another), updated from its root and let go.
fn chain(depth: usize) {
    let root = Signal::new(0_u64);
    let mut last = Computed::new(move || root.get());
    last.get();
    for _ in 0..depth {
        let prev = last;
        last = Computed::new(move || prev.get().wrapping_add(1));
        last.get();
    }
    let tail = last;
    let seen = Rc::new(Cell::new(0));
    let s = Rc::clone(&seen);
    let effect = Effect::new(move || s.set(tail.get()));
    root.set(10);
    assert_eq!(seen.get(), 10_u64.wrapping_add(u64::try_from(depth).unwrap()));
    effect.dispose();
    assert_eq!(graph().subscriptions, 0, "the whole chain let go, iteratively");
}

#[test]
fn a_chain_of_a_hundred_thousand_computeds_updates_without_recursion() {
    chain(100_000);
}

/// The plan's goal: a million deep (`cargo test -- --ignored`, release).
#[test]
#[ignore = "a million nodes: run with --release -- --ignored"]
fn a_chain_of_a_million_computeds_updates_without_recursion() {
    chain(1_000_000);
}

#[test]
fn a_signal_with_a_hundred_thousand_effects_notifies_them_all_once() {
    const N: u32 = 100_000;
    let a = Signal::new(0_i32);
    let runs = counter();
    let scope = Scope::new();
    scope.run(|| {
        for _ in 0..N {
            let r = Rc::clone(&runs);
            Effect::new(move || {
                a.get();
                bump(&r);
            });
        }
    });
    a.set(1);
    assert_eq!(runs.get(), N.saturating_mul(2));
    scope.dispose();
    assert_eq!(graph().effects, 0);
}

// ── Seeded comparison with a graph that recomputes everything ────────────

/// xorshift64*: the same sequence for a seed on every machine.
struct Rng(u64);

#[cfg(debug_assertions)]
fn snapshot_fault(f: impl FnOnce()) -> Option<String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .err()
        .map(|e| {
            let message = *e.downcast::<String>().expect("snapshot fault message");
            assert!(message.contains("stale snapshot"), "{message}");
            message
        })
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_body_restores_context_after_disposal_unwind_and_reentry() {
    let outer = Scope::new();
    let inner = Scope::new();
    let captured = Signal::new(1);
    let excluded = Signal::new(1);
    let aborted = Signal::new(1);
    body(outer, "outer", || {
        let handler = crate::Callback::new(move |()| excluded.get());
        assert_eq!(handler.call(()), Some(1));
        excluded.with_untracked(|_| ());
        assert_eq!(untrack(|| excluded.get()), 1);
        bind_getter(|| excluded.get());
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            body(inner, "inner", || {
                aborted.get();
                panic!("setup failed");
            })
        }));
        assert!(failed.is_err());
        captured.with(|_| ());
    });
    excluded.set(2);
    aborted.set(2);
    assert!(snapshot_fault(|| captured.replace(2)).is_some_and(|m| m.contains("outer")));
    outer.dispose();
    captured.update(|v| *v += 1);
    inner.dispose();
    for s in [excluded, aborted, captured] {
        s.dispose();
    }
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_computed_chain_releases_each_body_and_ignores_an_equal_set() {
    let count = Signal::new(1);
    let enabled = Computed::new(move || count.get() > 0);
    let shown = Computed::new(move || if enabled.get() { "enabled" } else { "disabled" });
    let first = Scope::new();
    let second = Scope::new();
    body(first, "first", || shown.get());
    body(second, "second", || enabled.get());
    count.set(1);
    // A different source may be masked by an arbitrary getter. Admission happens before the write.
    assert!(snapshot_fault(|| count.set(2)).is_some());
    first.dispose();
    assert!(snapshot_fault(|| count.set(0)).is_some_and(|s| s.contains("second")));
    second.dispose();
    count.set(0);
    assert_eq!(shown.get(), "disabled");
    count.dispose();
    shown.dispose();
    enabled.dispose();
}

#[test]
fn a_panicking_trigger_collector_lets_go_of_its_reader() {
    let signal = Signal::new(0);
    let before = graph();
    let failure = std::panic::catch_unwind(|| {
        trigger(|| {
            signal.get();
            panic!("collector interrupted");
        })
    });
    assert!(failure.is_err());
    assert_eq!(graph(), before);
    signal.set(1);
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_read_disposed_mid_body_cannot_capture_a_reused_slot() {
    let owner = Scope::new();
    let first = Signal::new(1);
    let other = Signal::new(2);
    body(owner, "ended", || {
        first.get();
        owner.dispose();
        other.get();
    });
    first.set(3);
    other.set(4);
    let owner = Scope::new();
    body(owner, "replacement", || first.get());
    first.dispose();
    let recycled = Signal::new(5);
    recycled.trigger();
    owner.dispose();
    other.dispose();
    recycled.dispose();
}

#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnapshotRead {
    Direct,
    Computed,
    Scope,
    Owned,
    Detached,
    Length,
    Iteration,
}

#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrokenSnapshot {
    Untracked(SnapshotRead),
    SilentTrigger,
    FirstInputOnly,
}

#[cfg(debug_assertions)]
fn snapshot_stream(seed: u64, broken: Option<BrokenSnapshot>) -> bool {
    use SnapshotRead::*;
    let mut rng = Rng(seed.wrapping_add(1));
    let signals = [Signal::new(0), Signal::new(0), Signal::new(0)];
    let derived = signals.map(|s| super::Computed::new(move || s.get()));
    let rows = signals.map(|_| Collection::new([0]));
    let paths = [Direct, Computed, Scope, Owned, Detached, Length, Iteration];
    let mut bodies = Vec::new();
    let mut matched = true;
    for _ in 0..32 {
        let which = rng.below(signals.len());
        let signal = signals[which];
        let path = paths[rng.below(paths.len())];
        let collection = matches!(path, Length | Iteration);
        let tracked = rng.below(2) == 0;
        let scope = super::Scope::new();
        body(scope, "generated body", || {
            let read = || match path {
                Direct => {
                    signal.get();
                }
                Computed => {
                    derived[which].get();
                }
                Scope => {
                    super::Scope::new().run(|| signal.get());
                }
                Owned => {
                    run_owned(owner(), || signal.get());
                }
                Detached => {
                    detached(|| signal.get());
                }
                Length => {
                    std::hint::black_box(rows[which].len());
                }
                Iteration => {
                    std::hint::black_box(rows[which].snapshot().iter().next());
                }
            };
            if !tracked {
                bind_getter(read);
            } else if broken == Some(BrokenSnapshot::Untracked(path)) {
                untracked(read);
            } else {
                read();
            }
        });
        bodies.push((scope, which, collection, tracked));
        if rng.below(2) == 0 {
            let removed = rng.below(bodies.len());
            bodies.swap_remove(removed).0.dispose();
        }
        let first = rng.below(signals.len());
        let second = rng.below(signals.len());
        let captured = |index, list| {
            bodies
                .iter()
                .any(|&(_, i, c, tracked)| tracked && i == index && c == list)
        };
        let (expected, fault) = match rng.below(3) {
            0 => (captured(first, true), snapshot_fault(|| rows[first].push(1))),
            1 => (
                captured(first, false),
                snapshot_fault(|| {
                    if broken != Some(BrokenSnapshot::SilentTrigger) {
                        signals[first].trigger();
                    }
                }),
            ),
            _ => (
                captured(first, false) || captured(second, true),
                snapshot_fault(|| {
                    trigger(|| {
                        signals[first].get();
                        if broken != Some(BrokenSnapshot::FirstInputOnly) {
                            std::hint::black_box(rows[second].len());
                        }
                    });
                }),
            ),
        };
        matched &= fault.is_some() == expected;
    }
    for (scope, _, _, _) in bodies {
        scope.dispose();
    }
    for row in rows {
        row.dispose();
    }
    for computed in derived {
        computed.dispose();
    }
    for signal in signals {
        signal.dispose();
    }
    matched
}

#[cfg(debug_assertions)]
#[test]
fn snapshot_referee_detects_a_broken_body_read() {
    use SnapshotRead::*;
    let variants = [Direct, Computed, Scope, Owned, Detached, Length, Iteration].map(BrokenSnapshot::Untracked);
    for step in variants
        .into_iter()
        .chain([BrokenSnapshot::SilentTrigger, BrokenSnapshot::FirstInputOnly])
    {
        assert!(
            (0..64).any(|seed| !snapshot_stream(seed, Some(step))),
            "missed broken {step:?}"
        );
    }
}

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next().checked_rem(u64::try_from(n.max(1)).unwrap()).unwrap()).unwrap()
    }
}

/// A computed node: reads `deps[0]`; if it is even, also `deps[1]`, else
/// `deps[2]` (its dependencies change as values do), then folds.
#[derive(Clone)]
struct Spec {
    deps: [usize; 3],
    modulo: i64,
}

fn eval(spec: &Spec, get: &dyn Fn(usize) -> i64) -> i64 {
    let first = get(spec.deps[0]);
    let second = if first % 2 == 0 {
        get(spec.deps[1])
    } else {
        get(spec.deps[2])
    };
    first.wrapping_add(second).rem_euclid(spec.modulo)
}

#[derive(Clone, Copy)]
enum Node {
    Signal(Signal<i64>),
    Computed(Computed<i64>),
}

impl Node {
    fn get(self) -> i64 {
        match self {
            Self::Signal(s) => s.get(),
            Self::Computed(c) => c.get(),
        }
    }
}

/// Graphs a local run checks; `ITERATIONS` (the one knob every seeded test
/// shares, `testing::seeds`) sets how many, `SEED` replays from one.
const GRAPHS: u64 = 1000;

/// An effect whose read set changes between runs: it reads `deps[0]`, then
/// `deps[1]` if that is even, else `deps[2]`, like a computed's `Spec`. It
/// lives in a scope of its own, so a step can dispose it either way.
struct Watcher {
    spec: Spec,
    scope: Scope,
    effect: Effect,
    alive: bool,
}

/// Which nodes `spec` reads when `get` gives the values.
fn reads(spec: &Spec, get: &[i64]) -> [usize; 2] {
    let first = spec.deps[0];
    [
        first,
        if get[first] % 2 == 0 {
            spec.deps[1]
        } else {
            spec.deps[2]
        },
    ]
}

#[test]
fn seeded_graphs_match_a_full_recompute_after_every_step() {
    crate::testing::run_seeded(GRAPHS, &[], seeded_graph);
}

#[expect(clippy::too_many_lines, reason = "one graph, built, driven and checked in order")]
fn seeded_graph(seed: u64) {
    #[cfg(debug_assertions)]
    assert!(
        snapshot_stream(seed, None),
        "snapshot fault disagrees with live mounts at seed {seed}"
    );
    let mut rng = Rng(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let scope = Scope::new();
    let signals = 2_usize.saturating_add(rng.below(6));
    let computeds = 1_usize.saturating_add(rng.below(25));
    let mut values: Vec<i64> = (0..signals).map(|_| i64::try_from(rng.below(10)).unwrap()).collect();
    let mut specs: Vec<Spec> = Vec::new();
    let nodes: Rc<RefCell<Vec<Node>>> = Rc::new(RefCell::new(Vec::new()));
    let evals = Rc::new(RefCell::new(vec![0_u32; signals.saturating_add(computeds)]));
    scope.run(|| {
        for &v in &values {
            nodes.borrow_mut().push(Node::Signal(Signal::new(v)));
        }
        for k in 0..computeds {
            let below = signals.saturating_add(k);
            let spec = Spec {
                deps: [rng.below(below), rng.below(below), rng.below(below)],
                modulo: 3_i64.saturating_add(i64::try_from(rng.below(5)).unwrap()),
            };
            specs.push(spec.clone());
            let all = Rc::clone(&nodes);
            let ev = Rc::clone(&evals);
            let me = below;
            let c = Computed::new(move || {
                bump_vec(&ev, me);
                let nodes: Vec<Node> = all.borrow().clone();
                eval(&spec, &|i| nodes[i].get())
            });
            nodes.borrow_mut().push(Node::Computed(c));
        }
    });
    // Effects, each watching one node, recording what it saw.
    let total = signals.saturating_add(computeds);
    let watched: Vec<usize> = (0..4).map(|_| rng.below(total)).collect();
    let seen: Rc<RefCell<Vec<Vec<i64>>>> = Rc::new(RefCell::new(vec![Vec::new(); watched.len()]));
    scope.run(|| {
        for (e, &w) in watched.iter().enumerate() {
            let node = nodes.borrow()[w];
            let s = Rc::clone(&seen);
            Effect::new(move || {
                let v = node.get();
                s.borrow_mut()[e].push(v);
            });
        }
    });
    // Effects with a read set that changes, one scope each; the steps
    // dispose some, by the scope or by the effect.
    let dyn_seen: Rc<RefCell<Vec<Vec<i64>>>> = Rc::new(RefCell::new(vec![Vec::new(); 4]));
    let mut watchers: Vec<Watcher> = Vec::new();
    scope.run(|| {
        for e in 0..4 {
            let spec = Spec {
                deps: [rng.below(total), rng.below(total), rng.below(total)],
                modulo: 3_i64.saturating_add(i64::try_from(rng.below(5)).unwrap()),
            };
            let own = Scope::new();
            let (s, all, sp) = (Rc::clone(&dyn_seen), Rc::clone(&nodes), spec.clone());
            let effect = own.run(|| {
                Effect::new(move || {
                    let nodes: Vec<Node> = all.borrow().clone();
                    let v = eval(&sp, &|i| nodes[i].get());
                    s.borrow_mut()[e].push(v);
                })
            });
            watchers.push(Watcher {
                spec,
                scope: own,
                effect,
                alive: true,
            });
        }
    });
    let oracle = |values: &[i64]| -> Vec<i64> {
        let mut all: Vec<i64> = values.to_vec();
        for spec in &specs {
            let v = eval(spec, &|i| all[i]);
            all.push(v);
        }
        all
    };
    let mut expected = oracle(&values);
    for step in 0..60 {
        let writes = 1_usize.saturating_add(rng.below(3));
        let before = expected.clone();
        let lens: Vec<usize> = seen.borrow().iter().map(Vec::len).collect();
        let dyn_lens: Vec<usize> = dyn_seen.borrow().iter().map(Vec::len).collect();
        // Dispose one watcher now and then, before the writes: it must
        // not run for them, and what it read must not keep it alive.
        if rng.below(8) == 0 {
            let w = rng.below(watchers.len());
            let by_scope = rng.below(2) == 0;
            let watcher = &mut watchers[w];
            if watcher.alive {
                if by_scope {
                    watcher.scope.dispose();
                    assert!(
                        !watcher.scope.is_alive(),
                        "seed {seed} step {step}: scope {w} alive after its dispose"
                    );
                } else {
                    watcher.effect.dispose();
                }
                watcher.alive = false;
                assert!(
                    !watcher.effect.is_alive(),
                    "seed {seed} step {step}: watcher {w} still alive"
                );
            }
        }
        batch(|| {
            for _ in 0..writes {
                let i = rng.below(signals);
                let v = i64::try_from(rng.below(10)).unwrap();
                values[i] = v;
                if let Node::Signal(s) = nodes.borrow()[i] {
                    s.set(v);
                }
            }
        });
        expected = oracle(&values);
        for (k, node) in nodes.borrow().iter().enumerate() {
            assert_eq!(node.get(), expected[k], "seed {seed} step {step}: node {k}");
        }
        for (e, &w) in watched.iter().enumerate() {
            let seen = seen.borrow();
            let ran = seen[e].len().saturating_sub(lens[e]);
            let changed = before[w] != expected[w];
            assert_eq!(
                ran,
                usize::from(changed),
                "seed {seed} step {step}: effect on {w} ran {ran}"
            );
            assert_eq!(seen[e].last().copied(), Some(expected[w]));
        }
        for (e, watcher) in watchers.iter().enumerate() {
            let seen = dyn_seen.borrow();
            let ran = seen[e].len().saturating_sub(dyn_lens[e]);
            // It reruns once when a node it read changed, by the read set
            // of its last run; a disposed one never runs again.
            let changed = reads(&watcher.spec, &before).iter().any(|&n| before[n] != expected[n]);
            assert_eq!(
                ran,
                usize::from(watcher.alive && changed),
                "seed {seed} step {step}: dynamic effect {e} (alive {}) ran {ran}",
                watcher.alive
            );
            if watcher.alive {
                assert_eq!(
                    seen[e].last().copied(),
                    Some(eval(&watcher.spec, &|i| expected[i])),
                    "seed {seed} step {step}: dynamic effect {e}"
                );
            }
        }
    }
    scope.dispose();
    assert_eq!(graph(), Graph::default(), "seed {seed}: the scope took everything");
}

fn bump_vec(v: &RefCell<Vec<u32>>, i: usize) {
    if let Some(n) = v.borrow_mut().get_mut(i) {
        *n = n.saturating_add(1);
    }
}

// ── Failure class 1 and forced writes, seeded (EPHYRA-FIX) ───────────────

/// Graphs a local run checks with panics and forced writes; fewer than
/// [`GRAPHS`], as each panic is caught and reported.
const PANIC_GRAPHS: u64 = 300;

/// What `spec` gives when `all` holds every node's value, `None` where
/// reading the node panics: a panic read is a panic, in read order.
fn eval_or_panic(spec: &Spec, all: &[Option<i64>]) -> Option<i64> {
    let first = all[spec.deps[0]]?;
    let second = if first % 2 == 0 {
        all[spec.deps[1]]?
    } else {
        all[spec.deps[2]]?
    };
    Some(first.wrapping_add(second).rem_euclid(spec.modulo))
}

/// The seeded comparison of `seeded_graph`, with the app code wrong in the
/// ordinary ways of failure class 1: a computed panics on one of its
/// values, and an effect lets the panic through, catches it, or panics
/// itself. Steps write, trigger, force by `update` and `replace`, and write
/// a value back in a batch (with or without a trigger inside). After every
/// step each node reads as a full recompute gives it (a panic where that
/// panics), and an effect whose node read cleanly at its last step runs
/// once if the node changed or (a signal) was forced, and never otherwise;
/// one whose node panicked since shows the node's value once it reads
/// cleanly again.
#[test]
fn seeded_panics_and_forced_writes_match_a_full_recompute_after_every_step() {
    crate::testing::run_seeded(PANIC_GRAPHS, &[], seeded_panics);
}

#[expect(clippy::too_many_lines, reason = "one graph, built, driven and checked in order")]
fn seeded_panics(seed: u64) {
    let mut rng = Rng(seed.wrapping_add(7).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let scope = Scope::new();
    let signals = 2_usize.saturating_add(rng.below(5));
    let computeds = 1_usize.saturating_add(rng.below(15));
    let mut values: Vec<i64> = (0..signals).map(|_| i64::try_from(rng.below(10)).unwrap()).collect();
    // A computed (one may fail its first run only: impure, transient), a
    // computed that catches the panic of the node it reads (-1 then), or a
    // mirror: a signal an effect keeps equal to `(src + add) % 10`, so a
    // flush passes through states a batch never wrote (a computed may panic
    // in one for a moment).
    enum Item {
        Computed(Spec, Option<i64>),
        Catching(usize),
        Mirror(usize, i64),
    }
    let mut items: Vec<Item> = Vec::new();
    let nodes: Rc<RefCell<Vec<Node>>> = Rc::new(RefCell::new(Vec::new()));
    scope.run(|| {
        for &v in &values {
            nodes.borrow_mut().push(Node::Signal(Signal::new(v)));
        }
        for k in 0..computeds {
            let below = signals.saturating_add(k);
            let shape = rng.below(8);
            if shape == 2 {
                let src = rng.below(below);
                items.push(Item::Catching(src));
                let node = nodes.borrow()[src];
                let c = Computed::new(move || caught(|| node.get()).unwrap_or(-1));
                nodes.borrow_mut().push(Node::Computed(c));
                continue;
            }
            if shape < 2 {
                let (src, add) = (rng.below(below), i64::try_from(rng.below(10)).unwrap());
                items.push(Item::Mirror(src, add));
                let m = Signal::new(0_i64);
                nodes.borrow_mut().push(Node::Signal(m));
                let node = nodes.borrow()[src];
                // Its first run panics if its source does: it stays 0.
                let _made = caught(|| {
                    Effect::new(move || m.set(node.get().wrapping_add(add).rem_euclid(10)));
                });
                continue;
            }
            let spec = Spec {
                deps: [rng.below(below), rng.below(below), rng.below(below)],
                modulo: 3_i64.saturating_add(i64::try_from(rng.below(5)).unwrap()),
            };
            let panics_on = (rng.below(2) == 0).then(|| i64::try_from(rng.below(7)).unwrap());
            let transient = Cell::new(rng.below(4) == 0);
            items.push(Item::Computed(spec.clone(), panics_on));
            let all = Rc::clone(&nodes);
            let c = Computed::new(move || {
                let nodes: Vec<Node> = all.borrow().clone();
                // First, so its first run fails whatever it reads.
                assert!(!transient.replace(false), "seeded transient panic");
                let v = eval(&spec, &|i| nodes[i].get());
                assert!(Some(v) != panics_on, "seeded app panic on {v}");
                v
            });
            nodes.borrow_mut().push(Node::Computed(c));
        }
    });
    // A mirror whose source panics keeps what its effect last wrote, maybe
    // in the middle of a flush: that one value is read from the graph.
    let oracle = |values: &[i64]| -> Vec<Option<i64>> {
        let mut all: Vec<Option<i64>> = values.iter().copied().map(Some).collect();
        for item in &items {
            let v = match item {
                Item::Computed(spec, panics_on) => eval_or_panic(spec, &all).filter(|v| Some(*v) != *panics_on),
                Item::Catching(src) => Some(all[*src].unwrap_or(-1)),
                Item::Mirror(src, add) => Some(match all[*src] {
                    Some(v) => v.wrapping_add(*add).rem_euclid(10),
                    None => nodes.borrow()[all.len()].get(),
                }),
            };
            all.push(v);
        }
        all
    };
    // Whether a node's value goes through a mirror: an effect on it may run
    // more than once in a flush, only its last value is known.
    let mut mirrored: Vec<bool> = vec![false; signals];
    for item in &items {
        let m = match item {
            Item::Computed(spec, _) => spec.deps.iter().any(|&d| mirrored[d]),
            Item::Catching(src) => mirrored[*src],
            Item::Mirror(..) => true,
        };
        mirrored.push(m);
    }
    // Effects, each watching one node: 0 lets its panic through, 1 catches
    // it, 2 catches it, records it, and panics itself.
    let total = signals.saturating_add(computeds);
    let watched: Vec<(usize, usize)> = (0..5).map(|_| (rng.below(total), rng.below(3))).collect();
    let seen: Rc<RefCell<Vec<Vec<Option<i64>>>>> = Rc::new(RefCell::new(vec![Vec::new(); watched.len()]));
    scope.run(|| {
        for (e, &(w, mode)) in watched.iter().enumerate() {
            let node = nodes.borrow()[w];
            let s = Rc::clone(&seen);
            // Its first run may panic (a transient computed's first run):
            // the warm-up below checks it ran again.
            let _made = caught(|| {
                Effect::new(move || {
                    let v = if mode == 0 {
                        Some(node.get())
                    } else {
                        caught(|| node.get())
                    };
                    s.borrow_mut()[e].push(v);
                    assert!(v.is_some() || mode == 1, "seeded effect panic");
                })
            });
        }
    });
    // A ghost: an effect that reads, inside `catch_unwind`, a computed that
    // a step disposes; after that it runs only for `g`, its other read, and
    // never for a node made in the disposed one's slot.
    let ghost_scope = scope.run(Scope::new);
    let gc = {
        let first = nodes.borrow()[0];
        ghost_scope.run(|| Computed::new(move || first.get()))
    };
    let g = scope.run(|| Signal::new(0_i64));
    let ghost_runs = counter();
    scope.run(|| {
        let r = Rc::clone(&ghost_runs);
        Effect::new(move || {
            g.get();
            let _read = caught(|| gc.get());
            bump(&r);
        });
    });
    let mut ghost_expected: Option<u32> = None;
    // Every node read, last first (a reader before what it reads, so a
    // transient computed fails under a reader that caches its fallback),
    // then first to last: each transient computed has failed and computed
    // again, read directly, outside any effect.
    let read_all = |order: &mut dyn Iterator<Item = usize>| {
        for k in order {
            let node = nodes.borrow()[k];
            let _read = caught(|| node.get());
        }
    };
    read_all(&mut (0..total).rev());
    read_all(&mut (0..total));
    let mut expected = oracle(&values);
    for (k, node) in nodes.borrow().iter().enumerate() {
        assert_eq!(caught(|| node.get()), expected[k], "seed {seed} warm-up: node {k}");
    }
    for (e, &(w, mode)) in watched.iter().enumerate() {
        if let Some(v) = expected[w] {
            let last = seen.borrow()[e].last().copied();
            assert_eq!(
                last,
                Some(Some(v)),
                "seed {seed} warm-up: effect {e} (mode {mode}) on {w}"
            );
        }
    }
    // Whether a watcher's node panicked since it last read cleanly.
    let mut stale: Vec<bool> = watched.iter().map(|&(w, _)| expected[w].is_none()).collect();
    for step in 0..60 {
        let before = expected.clone();
        let lens: Vec<usize> = seen.borrow().iter().map(Vec::len).collect();
        let mut forced = vec![false; signals];
        let signal = |i: usize| match nodes.borrow()[i] {
            Node::Signal(s) => s,
            Node::Computed(_) => unreachable!("signals come first"),
        };
        let kind = rng.below(11);
        let step_result = match kind {
            10 => {
                if ghost_scope.is_alive() {
                    ghost_scope.dispose();
                }
                // New nodes, one in the disposed computed's slot: made
                // before the ghost reads it and after.
                let mut new: Vec<Signal<i64>> = scope.run(|| (0..3).map(|_| Signal::new(0)).collect());
                let runs = ghost_runs.get().saturating_add(1);
                g.set(g.get_untracked().wrapping_add(1));
                assert_eq!(ghost_runs.get(), runs, "seed {seed} step {step}: the ghost runs for g");
                new.extend(scope.run(|| (0..3).map(|_| Signal::new(0)).collect::<Vec<_>>()));
                for s in new {
                    s.set(1);
                    s.trigger();
                }
                ghost_expected = Some(runs);
                Some(())
            }
            0..=5 => {
                let writes: Vec<(usize, i64)> = (0..1_usize.saturating_add(rng.below(3)))
                    .map(|_| (rng.below(signals), i64::try_from(rng.below(10)).unwrap()))
                    .collect();
                for &(i, v) in &writes {
                    values[i] = v;
                }
                caught(|| {
                    batch(|| {
                        for &(i, v) in &writes {
                            signal(i).set(v);
                        }
                    });
                })
            }
            6 => {
                let i = rng.below(signals);
                forced[i] = true;
                caught(|| signal(i).trigger())
            }
            7 => {
                let i = rng.below(signals);
                forced[i] = true;
                let s = signal(i);
                if rng.below(2) == 0 {
                    caught(|| s.update(|_| {}))
                } else {
                    let v = values[i];
                    caught(|| s.replace(v))
                }
            }
            _ => {
                // Written back: the value ends as it was.
                let i = rng.below(signals);
                let inside = rng.below(2) == 0;
                forced[i] = inside;
                let (s, v) = (signal(i), values[i]);
                caught(|| {
                    batch(|| {
                        s.set(v.wrapping_add(1));
                        if inside {
                            s.trigger();
                        }
                        s.set(v);
                    });
                })
            }
        };
        expected = oracle(&values);
        let raised = step_result.is_none();
        if let Some(runs) = ghost_expected {
            assert_eq!(
                ghost_runs.get(),
                runs,
                "seed {seed} step {step} (kind {kind}): the ghost follows a disposed node's slot"
            );
        }
        for (k, node) in nodes.borrow().iter().enumerate() {
            assert_eq!(
                caught(|| node.get()),
                expected[k],
                "seed {seed} step {step} (kind {kind}, raised {raised}): node {k}"
            );
        }
        for (e, &(w, mode)) in watched.iter().enumerate() {
            let seen = seen.borrow();
            let ran = seen[e].len().saturating_sub(lens[e]);
            let at = format!("seed {seed} step {step} (kind {kind}): effect {e} (mode {mode}) on {w} ran {ran}");
            match expected[w] {
                None => {
                    // One that catches saw the panic: its check of the node
                    // did not decide it.
                    if mode != 0 && !mirrored[w] && before[w].is_some() {
                        assert_eq!(seen[e].last().copied(), Some(None), "{at}: sees the panic");
                    }
                    stale[e] = true;
                }
                Some(v) => {
                    assert_eq!(seen[e].last().copied(), Some(Some(v)), "{at}: sees what the node holds");
                    if mirrored[w] {
                        // Runs for each state the flush passes through.
                    } else if stale[e] {
                        assert!(ran <= 1, "{at}");
                    } else {
                        let changed = before[w] != expected[w];
                        let force = w < signals && forced[w];
                        assert_eq!(ran, usize::from(changed || force), "{at}");
                    }
                    stale[e] = false;
                }
            }
        }
    }
    scope.dispose();
    assert_eq!(graph(), Graph::default(), "seed {seed}: the scope took everything");
}

// ── Freezing and parking (ADR-0026 "Leaving", D037) ──────────────────────

/// A frozen scope's effects run for no write and keep what they own; a
/// thaw runs each once against current state, the owner first, and they
/// follow writes again.
#[test]
fn a_frozen_scope_runs_nothing_and_a_thaw_runs_each_effect_once() {
    let log = log();
    let a = Signal::new(0_i32);
    let scope = Scope::new();
    let kept = scope.run(|| Signal::new(7_i32));
    let l = Rc::clone(&log);
    scope.run(|| {
        Effect::new(move || {
            push(&l, &format!("outer {}", a.get()));
            let li = Rc::clone(&l);
            Effect::new(move || push(&li, &format!("inner {}", a.get())));
        });
    });
    assert_eq!(take(&log), ["outer 0", "inner 0"]);
    scope.freeze();
    assert!(scope.is_frozen() && is_frozen(scope.id().owner_id()));
    a.set(1);
    a.set(2);
    assert!(take(&log).is_empty(), "frozen: no run");
    assert_eq!(kept.get_untracked(), 7, "what it owns lives");
    assert_eq!(runtime::freezing().0, 3, "the scope and both effects");
    scope.thaw();
    assert!(!scope.is_frozen());
    assert_eq!(
        take(&log),
        ["outer 2", "inner 2"],
        "once each, owner first, on current state"
    );
    a.set(3);
    assert_eq!(take(&log), ["outer 3", "inner 3"], "subscribed again");
    assert_eq!(runtime::freezing(), (0, false, false, 0), "nothing frozen: no gate");
    scope.dispose();
}

/// ADR-0026's case: a branch shown while a value is there is frozen in
/// the same update that takes the value away, before its effect's queued
/// run, which is skipped: it never sees the value gone.
#[test]
fn an_effect_queued_before_its_scope_froze_is_skipped() {
    let sel: Signal<Option<i32>> = Signal::new(Some(1));
    let scope = Scope::new();
    let seen = log();
    let s = Rc::clone(&seen);
    scope.run(|| {
        Effect::new(move || {
            let v = sel.get().expect("never run without a value");
            push(&s, &v.to_string());
        });
    });
    take(&seen);
    batch(|| {
        sel.set(None);
        scope.freeze();
    });
    assert!(take(&seen).is_empty());
    sel.set(Some(5));
    scope.thaw();
    assert_eq!(take(&seen), ["5"]);
    scope.dispose();
}

/// A part frozen on its own stays frozen through a thaw of what owns it,
/// and is thawed by its own thaw only once its owner is live.
#[test]
fn a_freeze_inside_a_frozen_tree_is_kept_through_the_outer_thaw() {
    let log = log();
    let a = Signal::new(0_i32);
    let outer = Scope::new();
    let (l1, l2) = (Rc::clone(&log), Rc::clone(&log));
    let inner = outer.run(|| {
        Effect::new(move || push(&l1, &format!("outer {}", a.get())));
        let inner = Scope::new();
        inner.run(|| Effect::new(move || push(&l2, &format!("inner {}", a.get()))));
        inner
    });
    take(&log);
    inner.freeze();
    outer.freeze();
    a.set(1);
    outer.thaw();
    assert_eq!(take(&log), ["outer 1"], "the inner part stays frozen");
    assert!(inner.is_frozen());
    a.set(2);
    assert_eq!(take(&log), ["outer 2"]);
    inner.thaw();
    assert_eq!(take(&log), ["inner 2"]);
    // Inner thawed while the outer is frozen: frozen until the outer thaws.
    outer.freeze();
    inner.freeze();
    inner.thaw();
    assert!(inner.is_frozen(), "its owner is frozen");
    a.set(3);
    assert!(take(&log).is_empty());
    outer.thaw();
    assert_eq!(take(&log), ["outer 3", "inner 3"]);
    outer.dispose();
    assert_eq!(runtime::freezing(), (0, false, false, 0));
}

/// What is made under a frozen owner waits for the thaw; disposing a
/// frozen scope runs its cleanups once and leaves nothing frozen.
#[test]
fn an_effect_made_under_a_frozen_owner_waits_and_a_frozen_scope_disposes_once() {
    let log = log();
    let a = Signal::new(0_i32);
    let scope = Scope::new();
    scope.freeze();
    let l = Rc::clone(&log);
    scope.run(|| {
        Effect::new(move || {
            push(&l, &format!("run {}", a.get()));
            let lc = Rc::clone(&l);
            on_cleanup(move || push(&lc, "cleanup"));
        });
    });
    assert!(take(&log).is_empty(), "made frozen: no first run");
    a.set(1);
    scope.thaw();
    assert_eq!(take(&log), ["run 1"]);
    scope.freeze();
    a.set(2);
    scope.dispose();
    assert_eq!(take(&log), ["cleanup"], "once, and no run");
    assert_eq!(runtime::freezing(), (0, false, false, 0));
}

/// D045 (3), class 13: the pending walk runs only while a commit is
/// pending, and costs one step per owner between the effect and the
/// pending control node: linear in the nesting, nothing per effect beyond.
#[test]
fn the_pending_walk_is_linear_and_runs_only_while_pending() {
    let walked = |depth: usize| -> (u64, u64) {
        let sel = Signal::new(0_i32);
        let top = Scope::new();
        top.control();
        let tracker = top.run(|| RenderNode::new(|| ()));
        tracker.structure(top);
        tracker.track(|| sel.get());
        // `depth` scopes nested under the control node, each controlled.
        let mut inner = top;
        for _ in 0..depth {
            inner = inner.run(Scope::new);
        }
        let reset = || runtime::with(|rt| rt.walked.set(0));
        let steps = || runtime::with(|rt| rt.walked.get());
        let a = Signal::new(0_i32);
        reset();
        inner.run(|| {
            Effect::new(move || {
                let _ = a.get();
            })
        });
        a.set(1);
        let idle = steps();
        sel.set(1);
        assert!(structure_pending());
        reset();
        a.set(2);
        let pending = steps();
        top.begin_structure();
        tracker.track(|| sel.get());
        top.end_structure();
        top.dispose();
        (idle, pending)
    };
    let (idle_10, pending_10) = walked(10);
    let (idle_100, pending_100) = walked(100);
    assert_eq!((idle_10, idle_100), (0, 0), "no walk while nothing is pending");
    assert!(
        pending_10 > 0 && pending_100 <= pending_10.saturating_mul(12),
        "the walk grows with the nesting, linearly: 10 deep {pending_10}, 100 deep {pending_100}"
    );
    assert!(pending_100 >= 100, "it walks the owners between: {pending_100}");
}

/// D037: a control node's source tracker notified marks a structure
/// commit pending; a controlled effect due meanwhile is parked, and runs
/// when the commit is whole, unless the commit froze it. An effect not
/// under a control node runs at the end of its batch as ever.
#[test]
fn controlled_effects_wait_for_a_pending_structure_commit() {
    let sel: Signal<Option<i32>> = Signal::new(Some(1));
    let marks = counter();
    let m = Rc::clone(&marks);
    let control = Scope::new();
    control.control();
    let tracker = control.run(|| RenderNode::new(move || bump(&m)));
    tracker.structure(control);
    tracker.track(|| sel.with(Option::is_some));
    let (kept, leaving) = control.run(|| (Scope::new(), Scope::new()));
    let seen = log();
    let (s1, s2, s3) = (Rc::clone(&seen), Rc::clone(&seen), Rc::clone(&seen));
    kept.run(|| Effect::new(move || push(&s1, &format!("kept {:?}", sel.get()))));
    leaving.run(|| Effect::new(move || push(&s2, &format!("leaving {}", sel.get().expect("a value")))));
    let free = Scope::new();
    free.run(|| Effect::new(move || push(&s3, &format!("free {:?}", sel.get()))));
    take(&seen);

    sel.set(None);
    assert_eq!(marks.get(), 1, "the control node is marked");
    assert_eq!(take(&seen), ["free None"], "only what no control node holds ran");
    let (_, pending, gate, parked) = runtime::freezing();
    assert!(pending && gate && structure_pending());
    assert_eq!(parked, 2);
    // The commit: the branch whose value went leaves.
    control.begin_structure();
    leaving.freeze();
    tracker.track(|| sel.with(Option::is_some));
    control.end_structure();
    assert_eq!(
        take(&seen),
        ["kept None"],
        "the parked effects ran, the frozen one skipped"
    );
    assert!(!runtime::freezing().1);
    // Nothing pending: controlled effects run at once again.
    let shown = Signal::new(0_i32);
    let s4 = Rc::clone(&seen);
    kept.run(|| Effect::new(move || push(&s4, &format!("shown {}", shown.get()))));
    take(&seen);
    shown.set(1);
    assert_eq!(take(&seen), ["shown 1"]);
    leaving.dispose();
    control.dispose();
    free.dispose();
    assert_eq!(runtime::freezing(), (0, false, false, 0));
}

/// What [`equal_computed_control`] gives: the source, the effect's
/// source, the control node, its tracker and Computed, the effect's log,
/// the tracker's marks.
type EqualControl = (
    Signal<Option<i32>>,
    Signal<i32>,
    Scope,
    RenderNode,
    Computed<bool>,
    Log,
    Rc<Cell<u32>>,
);

/// A control node whose tracker reads `sel` through a Computed (a value
/// of at least 0) that re-runs equal for every other value on the same
/// side, a kept effect under it reading `inner`.
fn equal_computed_control() -> EqualControl {
    let sel: Signal<Option<i32>> = Signal::new(Some(1));
    let inner = Signal::new(0_i32);
    let marks = counter();
    let m = Rc::clone(&marks);
    let control = Scope::new();
    control.control();
    let some = control.run(|| Computed::new(move || sel.with(|s| s.is_some_and(|v| v >= 0))));
    let tracker = control.run(|| RenderNode::new(move || bump(&m)));
    tracker.structure(control);
    tracker.track(|| some.get());
    let kept = control.run(Scope::new);
    let seen = log();
    let s = Rc::clone(&seen);
    kept.run(|| Effect::new(move || push(&s, &format!("inner {}", inner.get()))));
    take(&seen);
    (sel, inner, control, tracker, some, seen, marks)
}

/// GUI-SHOW-DEDUP (issue 309): a tracker notified through a Computed that
/// re-ran equal is clean, and the pending its notification made ends: what
/// the control node holds runs at once, not at the next real change.
#[test]
fn an_equal_computed_ends_the_pending_its_tracker_made() {
    let (sel, inner, control, _tracker, _some, seen, marks) = equal_computed_control();
    sel.set(Some(2));
    assert_eq!(marks.get(), 0, "equal: the control node is not marked");
    assert_eq!(
        runtime::freezing(),
        (0, false, false, 0),
        "nothing pending, nothing held"
    );
    inner.set(1);
    assert_eq!(take(&seen), ["inner 1"], "the effect under the control node runs");
    control.dispose();
}

/// GUI-SHOW-DEDUP, a commit under way (`AGAIN`): an equal re-run during the
/// commit drops only the second commit it asked for. The pending stays
/// until the commit's end, so an effect under the control node still waits
/// for it, and runs then.
#[test]
fn an_equal_rerun_during_a_commit_keeps_the_commit_pending_to_its_end() {
    let (sel, inner, control, tracker, some, seen, _marks) = equal_computed_control();
    sel.set(Some(-1));
    assert!(structure_pending(), "a real change: the commit is pending");
    control.begin_structure();
    tracker.track(|| some.get());
    // During the commit: the effect's source, and equal re-runs of the key.
    inner.set(1);
    sel.set(Some(-3));
    sel.set(None);
    assert_eq!(take(&seen), Vec::<String>::new(), "held while the commit is under way");
    assert!(structure_pending(), "still pending until the commit ends");
    control.end_structure();
    assert_eq!(take(&seen), ["inner 1"], "released at the commit's end");
    assert_eq!(runtime::freezing(), (0, false, false, 0));
    control.dispose();
}

/// GUI-SHOW-DEDUP, disposal mid-flight (class 3): the control node is
/// disposed while its tracker's equal notification is queued, and while
/// pending from a real change. The count of pending nodes comes back to
/// zero once each, and the engine goes on.
#[test]
fn a_control_node_disposed_while_pending_leaves_nothing_pending() {
    let (sel, _inner, control, _tracker, _some, _seen, _marks) = equal_computed_control();
    batch(|| {
        sel.set(Some(5));
        control.dispose();
    });
    assert_eq!(runtime::freezing(), (0, false, false, 0), "queued then disposed");

    let (sel, _inner, control, _tracker, _some, _seen, _marks) = equal_computed_control();
    sel.set(None);
    assert!(structure_pending());
    // Another equal re-run reaches the disposed one's slot: no effect.
    control.dispose();
    sel.set(Some(6));
    assert_eq!(runtime::freezing(), (0, false, false, 0), "pending then disposed");

    let (sel, inner, control, _tracker, _some, seen, _marks) = equal_computed_control();
    sel.set(Some(7));
    inner.set(2);
    assert_eq!(take(&seen), ["inner 2"], "the engine goes on");
    control.dispose();
}

/// D037: in a fork, freezing and thawing write the arena only through its
/// logged steps; rolled back, the arena is exactly as it was.
#[cfg(debug_assertions)]
#[test]
fn a_freeze_or_thaw_in_a_fork_rolls_back_whole() {
    let a = Signal::new(0_i32);
    let ran = counter();
    let r = Rc::clone(&ran);
    let scope = Scope::new();
    scope.run(|| {
        Effect::new(move || {
            a.get();
            bump(&r);
            Effect::new(move || {
                a.get();
            });
        });
    });
    let before = runtime::digest();
    crate::engine::in_cold_frame(|| scope.freeze());
    assert_eq!(runtime::digest(), before, "a freeze rolled back");
    a.set(1);
    assert_eq!(ran.get(), 2, "live, it still runs");
    scope.freeze();
    let frozen = runtime::digest();
    crate::engine::in_cold_frame(|| scope.thaw());
    assert_eq!(runtime::digest(), frozen, "a thaw rolled back");
    assert!(scope.is_frozen());
    a.set(2);
    assert_eq!(ran.get(), 2);
    scope.thaw();
    assert_eq!(ran.get(), 3);
    scope.dispose();
}

/// Watchers grouped under scopes that steps freeze, thaw, write and
/// dispose, against the graph that recomputes everything: a frozen
/// watcher never runs; one that becomes live runs once, on current state,
/// if what it read changed while it was not (ADR-0036: freezing keeps its
/// links, so the thaw knows), else not at all; a live one runs once per
/// change of what it read.
#[test]
fn seeded_freezing_matches_a_full_recompute_after_every_step() {
    crate::testing::run_seeded(GRAPHS, &[], seeded_freezing);
}

#[expect(clippy::too_many_lines, reason = "one graph, built, driven and checked in order")]
fn seeded_freezing(seed: u64) {
    struct Frozen {
        spec: Spec,
        group: usize,
        scope: Scope,
        own: bool,
        alive: bool,
    }
    let mut rng = Rng(seed.wrapping_add(7).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let root = Scope::new();
    let signals = 2_usize.saturating_add(rng.below(5));
    let computeds = 1_usize.saturating_add(rng.below(10));
    let mut values: Vec<i64> = (0..signals).map(|_| i64::try_from(rng.below(10)).unwrap()).collect();
    let mut specs: Vec<Spec> = Vec::new();
    let nodes: Rc<RefCell<Vec<Node>>> = Rc::new(RefCell::new(Vec::new()));
    root.run(|| {
        for &v in &values {
            nodes.borrow_mut().push(Node::Signal(Signal::new(v)));
        }
        for k in 0..computeds {
            let below = signals.saturating_add(k);
            let spec = Spec {
                deps: [rng.below(below), rng.below(below), rng.below(below)],
                modulo: 3_i64.saturating_add(i64::try_from(rng.below(5)).unwrap()),
            };
            specs.push(spec.clone());
            let all = Rc::clone(&nodes);
            let c = Computed::new(move || {
                let nodes: Vec<Node> = all.borrow().clone();
                eval(&spec, &|i| nodes[i].get())
            });
            nodes.borrow_mut().push(Node::Computed(c));
        }
    });
    let total = signals.saturating_add(computeds);
    let oracle = |values: &[i64]| -> Vec<i64> {
        let mut all: Vec<i64> = values.to_vec();
        for spec in &specs {
            let v = eval(spec, &|i| all[i]);
            all.push(v);
        }
        all
    };
    // Two groups, each a scope holding three watchers, each in a scope.
    let groups: Vec<Scope> = root.run(|| (0..2).map(|_| Scope::new()).collect());
    let mut group_frozen = [false; 2];
    let seen: Rc<RefCell<Vec<Vec<i64>>>> = Rc::new(RefCell::new(vec![Vec::new(); 6]));
    let mut watchers: Vec<Frozen> = Vec::new();
    for w in 0..6_usize {
        let group = w / 3;
        let spec = Spec {
            deps: [rng.below(total), rng.below(total), rng.below(total)],
            modulo: 3_i64.saturating_add(i64::try_from(rng.below(5)).unwrap()),
        };
        let (s, all, sp) = (Rc::clone(&seen), Rc::clone(&nodes), spec.clone());
        let scope = groups[group].run(Scope::new);
        scope.run(|| {
            Effect::new(move || {
                let nodes: Vec<Node> = all.borrow().clone();
                let v = eval(&sp, &|i| nodes[i].get());
                s.borrow_mut()[w].push(v);
            });
        });
        watchers.push(Frozen {
            spec,
            group,
            scope,
            own: false,
            alive: true,
        });
    }
    let live = |w: &Frozen, gf: &[bool; 2]| w.alive && !w.own && !gf[w.group];
    let mut expected = oracle(&values);
    // Per watcher: something it read changed while it was not live.
    let mut stale = [false; 6];
    for step in 0..80 {
        let was: Vec<bool> = watchers.iter().map(|w| live(w, &group_frozen)).collect();
        let lens: Vec<usize> = seen.borrow().iter().map(Vec::len).collect();
        let before = expected.clone();
        let op = rng.below(10);
        match op {
            0 | 1 => {
                let w = rng.below(watchers.len());
                let x = &mut watchers[w];
                if x.alive {
                    if x.own {
                        x.scope.thaw();
                    } else {
                        x.scope.freeze();
                    }
                    x.own = !x.own;
                }
            }
            2 => {
                let g = rng.below(2);
                if group_frozen[g] {
                    groups[g].thaw();
                } else {
                    groups[g].freeze();
                }
                group_frozen[g] = !group_frozen[g];
            }
            3 => {
                let w = rng.below(watchers.len());
                let x = &mut watchers[w];
                if x.alive {
                    x.scope.dispose();
                    x.alive = false;
                }
            }
            _ => {
                let writes = 1_usize.saturating_add(rng.below(3));
                batch(|| {
                    for _ in 0..writes {
                        let i = rng.below(signals);
                        let v = i64::try_from(rng.below(10)).unwrap();
                        values[i] = v;
                        if let Node::Signal(s) = nodes.borrow()[i] {
                            s.set(v);
                        }
                    }
                });
                expected = oracle(&values);
            }
        }
        for (k, node) in nodes.borrow().iter().enumerate() {
            assert_eq!(node.get(), expected[k], "seed {seed} step {step}: node {k}");
        }
        for (w, x) in watchers.iter().enumerate() {
            let now = live(x, &group_frozen);
            assert_eq!(
                x.scope.is_alive() && x.scope.is_frozen(),
                x.alive && !now,
                "seed {seed} step {step}: watcher {w} frozen state"
            );
            let ran = seen.borrow()[w].len().saturating_sub(lens[w]);
            let changed = reads(&x.spec, &before).iter().any(|&n| before[n] != expected[n]);
            // ADR-0036 (Vue 3.5's pause): one that becomes live runs once
            // if something it read changed while it was not (a sticky
            // flag: changed and changed back still counts), else not.
            let want = if now && !was[w] {
                usize::from(stale[w] || changed)
            } else if now {
                usize::from(changed)
            } else {
                0
            };
            if now {
                stale[w] = false;
            } else if changed {
                stale[w] = true;
            }
            assert_eq!(
                ran, want,
                "seed {seed} step {step} op {op}: watcher {w} (live {now}, was {}) ran {ran}",
                was[w]
            );
            if now {
                assert_eq!(
                    seen.borrow()[w].last().copied(),
                    Some(eval(&x.spec, &|i| expected[i])),
                    "seed {seed} step {step}: watcher {w} saw a stale value"
                );
            }
        }
    }
    root.dispose();
    assert_eq!(graph(), Graph::default(), "seed {seed}: the scope took everything");
    assert_eq!(runtime::freezing(), (0, false, false, 0), "seed {seed}");
}

// ── Allocation-free steady state ─────────────────────────────────────────

#[test]
fn a_steady_update_reuses_its_links() {
    let a = Signal::new(0_i32);
    let b = Computed::new(move || a.get().saturating_add(1));
    let sink = Rc::new(Cell::new(0));
    let s = Rc::clone(&sink);
    Effect::new(move || s.set(b.get()));
    a.set(1);
    let links = graph().subscriptions;
    for v in 2..1000 {
        a.set(v);
    }
    assert_eq!(graph().subscriptions, links, "links were reused, not remade");
    assert_eq!(sink.get(), 1000);
}

#[test]
fn a_timer_set_again_by_an_owned_timer_is_owned_and_ends_with_its_scope() {
    crate::clock::script(std::time::Duration::ZERO);
    let ticks = counter();
    let t = Rc::clone(&ticks);
    let scope = Scope::detached();
    fn arm(t: Rc<Cell<u32>>) {
        crate::clock::after(std::time::Duration::from_millis(10), move || {
            bump(&t);
            arm(Rc::clone(&t));
        });
    }
    scope.run(|| arm(t));
    crate::clock::advance_to(std::time::Duration::from_millis(35));
    assert_eq!(ticks.get(), 3);
    scope.dispose();
    crate::clock::advance_to(std::time::Duration::from_millis(100));
    assert_eq!(ticks.get(), 3, "no timer outlives its scope");
}

/// A scope that owned many signals leaves no room behind in its freed slot:
/// kept, such lists spread over the free slots as they are reused, and the
/// heap keeps them.
#[test]
fn a_disposed_owner_leaves_no_list_in_its_slot() {
    for _ in 0..3 {
        let scope = Scope::detached();
        scope.run(|| {
            for i in 0..1000_u32 {
                let _ = Signal::new(i);
            }
        });
        scope.dispose();
        let small = Scope::detached();
        small.run(|| Signal::new(0_u32));
        small.dispose();
    }
    assert_eq!(runtime::with(|rt| rt.free_owned_capacity()), 0);
}

/// The effects a render makes all run once it returns, though one of them
/// panics: the panic goes on after the last has run.
#[test]
fn a_panicking_deferred_effect_leaves_none_after_it_unrun() {
    let ran = counter();
    let r = Rc::clone(&ran);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime::rendering("panics", || {
            let _first = Effect::new(|| panic!("the first effect fails"));
            let r = Rc::clone(&r);
            let _second = Effect::new(move || bump(&r));
        });
    }));
    assert!(out.is_err(), "the panic goes on");
    assert_eq!(ran.get(), 1, "the effect after it ran");
}

/// What a deferred effect reads is read in the effect phase, not the
/// render's: a paint-phase write of it is not late for a render.
#[test]
fn a_deferred_effects_reads_are_no_renders() {
    let x = Signal::new(0_u32);
    runtime::begin_frame();
    runtime::in_phase(Phase::Render, false, || {
        runtime::rendering("reads", || {
            let _e = Effect::new(move || {
                let _ = x.get();
            });
        });
    });
    drop(runtime::take_late_writes());
    runtime::in_phase(Phase::Paint, false, || x.set(1));
    assert!(
        runtime::take_late_writes().is_empty(),
        "read by the effect, not by a render"
    );
    runtime::in_phase(Phase::Idle, false, || {});
}

/// A cold re-render that panics leaves nothing cold behind it: the
/// effects a later live render makes still run.
#[cfg(debug_assertions)]
#[test]
fn a_panicking_cold_render_leaves_later_effects_running() {
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _cold = crate::engine::ColdFrame::begin();
        runtime::rendering("cold", || panic!("the cold render fails"))
    }));
    assert!(out.is_err(), "the panic goes on");
    let ran = counter();
    let r = Rc::clone(&ran);
    runtime::rendering("live", || {
        let r = Rc::clone(&r);
        let _e = Effect::new(move || bump(&r));
    });
    assert_eq!(ran.get(), 1, "a live render's effect runs");
}

/// Two cleanups of a scope, the first panicking: the second runs all the
/// same as the scope is disposed, and the panic goes on.
#[test]
fn a_panicking_cleanup_leaves_none_after_it_unrun() {
    let ran = counter();
    let r = Rc::clone(&ran);
    let scope = Scope::new();
    scope.run(|| {
        on_cleanup(|| panic!("the first cleanup fails"));
        on_cleanup(move || bump(&r));
    });
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scope.dispose()));
    assert!(out.is_err(), "the panic goes on");
    assert_eq!(ran.get(), 1, "the cleanup after it ran");
}

/// The effect-run hot path, timed (D037's budget: freeze and parking add
/// at most one predictable branch per run when nothing is frozen or
/// pending). A measurement, run before and after in the build it runs in:
/// `cargo test -p gui --release --lib -- --ignored effect_run_timing --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn effect_run_timing() {
    let best = |f: &dyn Fn()| {
        (0..7)
            .map(|_| {
                let t = std::time::Instant::now();
                f();
                t.elapsed()
            })
            .min()
            .unwrap_or_default()
    };
    // Fan-out: one signal, 10 000 effects, 100 writes.
    let scope = Scope::new();
    let hits = Rc::new(Cell::new(0_u64));
    let src = Signal::new(0_u64);
    scope.run(|| {
        for _ in 0..10_000 {
            let h = Rc::clone(&hits);
            Effect::new(move || h.set(h.get().wrapping_add(src.get())));
        }
    });
    let fan = best(&|| {
        for _ in 0..100 {
            src.update(|v| *v = v.wrapping_add(1));
        }
    });
    // Chains: 1 000 signals, each read by an effect, written in one batch.
    let sigs: Vec<Signal<u64>> = scope.run(|| (0..1_000_u64).map(Signal::new).collect());
    scope.run(|| {
        for &s in &sigs {
            let h = Rc::clone(&hits);
            Effect::new(move || h.set(h.get().wrapping_add(s.get())));
        }
    });
    let batched = best(&|| {
        for _ in 0..100 {
            batch(|| {
                for s in &sigs {
                    s.update(|v| *v = v.wrapping_add(1));
                }
            });
        }
    });
    eprintln!(
        "effect runs: fan-out {:.1} ns/run, batched {:.1} ns/run ({})",
        f64::from(u32::try_from(fan.as_nanos()).unwrap_or(u32::MAX)) / 1.0e6,
        f64::from(u32::try_from(batched.as_nanos()).unwrap_or(u32::MAX)) / 1.0e5,
        hits.get() % 2
    );
    scope.dispose();
}

/// Review r14 D: an engine commit step is one batch, its effects run once
/// it is whole; one that flushes part way (an effect run inside it) is
/// caught in a debug build.
#[test]
fn an_effect_run_inside_an_engine_commit_step_is_caught() {
    let (a, b) = (Signal::new(0_u32), Signal::new(0_u32));
    let seen = log();
    let s = Rc::clone(&seen);
    let _e = Effect::new(move || push(&s, &format!("{} {}", a.get(), b.get())));
    take(&seen);
    crate::engine::commit_here(|_| {
        a.set(1);
        b.set(1);
    });
    assert_eq!(take(&seen), ["1 1"], "one run, the step whole");
    let flushed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::engine::commit_here(|_| {
            a.set(2);
            // What a step must never do: flush part way.
            runtime::flush();
        });
    }));
    assert_eq!(flushed.is_err(), cfg!(debug_assertions), "caught in a debug build");
}
