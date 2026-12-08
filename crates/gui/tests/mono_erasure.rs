//! GUI-MONO failure classes (D269, handoff "Revision D269"): the engine-local
//! access chain (`EngineKey::with`, the reactive runtime's one gate) stays
//! generic over the caller's closure, its cold and debug-only steps moved out
//! of line, and every closure handed to it from a closure-generic fn moved
//! into a non-generic helper. These pin what that move must keep: a closure
//! that panics leaves every borrow released and its panic intact (class 1), a
//! closure that reaches the engine again works or gets today's misuse fault
//! (class 2), an owner disposed while its code runs leaves the engine correct
//! (class 3), and a cleanup refused for want of an owner is dropped outside
//! the runtime's borrow, so its captures' destructors may use signals.

use gui::reactive::{Computed, Effect, Scope, Signal, on_cleanup};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

gui::engine_local! {
    [Fresh] static FIRST: RefCell<u32> = RefCell::new(0);
    [Fresh] static SECOND: Cell<u32> = Cell::new(0);
}

/// The text of a panic's payload.
fn text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

// ── Class 1: a panic part-way ─────────────────────────────────────────────

/// A closure given to an engine-local piece panics: its own panic comes out
/// (no fault of the engine's in its place), what it wrote stays, and the
/// piece is free for the next access, shared and exclusive.
#[test]
fn class_1_a_panicking_engine_local_closure_leaves_the_piece_free() {
    let out = catch_unwind(AssertUnwindSafe(|| {
        FIRST.with(|c| {
            *c.borrow_mut() = 5;
            panic!("app code panicked inside the piece");
        });
    }));
    let Err(payload) = out else {
        panic!("the closure's panic came out");
    };
    assert_eq!(text(&*payload), "app code panicked inside the piece");
    assert_eq!(
        FIRST.with(|c| *c.borrow()),
        5,
        "what the closure wrote before its panic stays"
    );
    FIRST.with_borrow_mut(|v| *v += 1);
    assert_eq!(FIRST.with(|c| *c.borrow()), 6, "the piece is free again");
    assert!(FIRST.with(|c| c.try_borrow_mut().is_ok()), "no borrow is left behind");
}

/// A closure given to `Signal::with` panics: its panic comes out, and the
/// runtime and the signal are free: a write runs what read it, a computed
/// over it recomputes.
#[test]
fn class_1_a_panicking_read_leaves_the_runtime_free() {
    let scope = Scope::new();
    let (s, runs) = (Signal::new(1_i32), Rc::new(Cell::new(0_u32)));
    let r = Rc::clone(&runs);
    let double = scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
        Computed::new(move || s.get() * 2)
    });
    assert_eq!(double.get(), 2);
    let out = catch_unwind(AssertUnwindSafe(|| s.with(|_| -> i32 { panic!("a reader panicked") })));
    let Err(payload) = out else {
        panic!("the reader's panic came out");
    };
    assert_eq!(text(&*payload), "a reader panicked");
    s.set(4);
    assert_eq!(runs.get(), 2, "the effect ran for the write after the panic");
    assert_eq!(double.get(), 8, "the computed follows the write");
    assert_eq!(s.with(|v| *v), 4);
    scope.dispose();
}

/// A closure given to `Signal::update` panics before it writes: the signal
/// keeps its value, nothing runs, and the next update works.
#[test]
fn class_1_a_panicking_update_leaves_the_signal_as_it_was() {
    let scope = Scope::new();
    let (s, runs) = (Signal::new(1_i32), Rc::new(Cell::new(0_u32)));
    let r = Rc::clone(&runs);
    scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
    });
    let out = catch_unwind(AssertUnwindSafe(|| s.update(|_| panic!("an update panicked"))));
    assert!(out.is_err());
    assert_eq!(s.get_untracked(), 1);
    assert_eq!(runs.get(), 1, "a panicked update wakes nothing");
    s.update(|v| *v = 3);
    assert_eq!((s.get_untracked(), runs.get()), (3, 2), "the next update works");
    scope.dispose();
}

/// A computed's getter panics: reading it panics with the getter's panic,
/// and once its input changes it computes again.
#[test]
fn class_1_a_panicking_getter_computes_again_later() {
    let scope = Scope::new();
    let s = Signal::new(0_i32);
    let c = scope.run(|| {
        Computed::new(move || {
            let v = s.get();
            assert!(v != 1, "the getter panicked on 1");
            v * 10
        })
    });
    assert_eq!(c.get(), 0);
    s.set(1);
    let out = catch_unwind(AssertUnwindSafe(|| c.get()));
    let Err(payload) = out else {
        panic!("the getter's panic came out");
    };
    assert!(
        text(&*payload).contains("the getter panicked on 1"),
        "{}",
        text(&*payload)
    );
    s.set(2);
    assert_eq!(c.get(), 20);
    assert_eq!(c.with(|v| *v), 20);
    scope.dispose();
}

// ── Class 2: re-entry ─────────────────────────────────────────────────────

/// A closure given to one piece reaches another piece, and the same piece
/// again, shared: each access answers.
#[test]
fn class_2_an_engine_local_closure_reaches_another_piece_and_itself() {
    FIRST.with(|c| *c.borrow_mut() = 7);
    let got = FIRST.with(|a| {
        let a = *a.borrow();
        SECOND.set(a + 1);
        let again = FIRST.with(|b| *b.borrow());
        let other = SECOND.with(Cell::get);
        (a, again, other)
    });
    assert_eq!(got, (7, 7, 8));
}

/// Reads nested in reads (a signal's `with` inside another's, a computed's
/// inside a signal's), and a write inside a read that runs its effect once
/// the read has let go.
#[test]
fn class_2_reads_nested_in_reads_and_a_write_inside_a_read() {
    let scope = Scope::new();
    let (a, b, seen) = (Signal::new(2_i32), Signal::new(3_i32), Rc::new(Cell::new(0_i32)));
    let s = Rc::clone(&seen);
    let sum = scope.run(|| {
        Effect::new(move || s.set(b.get()));
        Computed::new(move || a.get() + b.get())
    });
    let got = a.with(|x| b.with(|y| sum.with(|z| x + y + z)));
    assert_eq!(got, 10);
    a.with(|x| {
        b.set(*x * 10);
        assert_eq!(seen.get(), 3, "the effect waits until the read lets go");
    });
    assert_eq!(seen.get(), 20, "then it ran");
    assert_eq!(sum.get(), 22);
    scope.dispose();
}

/// `Signal::update`'s closure reads the signal it changes: today's misuse
/// fault, with today's text, and the signal is usable after it.
#[test]
fn class_2_a_read_inside_its_own_update_is_the_misuse_fault() {
    let s = Signal::new(1_i32);
    let out = catch_unwind(AssertUnwindSafe(|| {
        s.update(|v| {
            let read = s.get_untracked();
            *v = read + 1;
        });
    }));
    let Err(payload) = out else {
        panic!("a read inside its own update is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("was read while its own `update` changes it"),
        "the misuse text: {message}"
    );
    assert_eq!(s.get_untracked(), 1);
    s.set(5);
    assert_eq!(s.get_untracked(), 5);
    s.dispose();
}

/// `Signal::with`'s closure writes the signal it reads: today's misuse
/// fault, with today's text.
#[test]
fn class_2_a_write_inside_its_own_read_is_the_misuse_fault() {
    let s = Signal::new(1_i32);
    let out = catch_unwind(AssertUnwindSafe(|| s.with(|_| s.set(2))));
    let Err(payload) = out else {
        panic!("a write inside its own read is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("was written while it is being read"),
        "the misuse text: {message}"
    );
    assert_eq!(s.get_untracked(), 1);
    s.dispose();
}

// ── Class 3: disposal mid-flight ──────────────────────────────────────────

/// An effect disposes its own scope while it runs: the run ends normally,
/// the effect never runs again, and the runtime stays usable.
#[test]
fn class_3_an_effect_disposes_its_own_scope_while_it_runs() {
    let s = Signal::new(0_i32);
    let runs = Rc::new(Cell::new(0_u32));
    let scope = Scope::new();
    let (r, held) = (Rc::clone(&runs), Rc::new(Cell::new(Some(scope))));
    let h = Rc::clone(&held);
    scope.run(|| {
        Effect::new(move || {
            r.set(r.get() + 1);
            if s.get() == 1
                && let Some(own) = h.take()
            {
                own.dispose();
            }
        });
    });
    s.set(1);
    assert_eq!(runs.get(), 2);
    assert!(!scope.is_alive(), "the scope is gone");
    s.set(2);
    assert_eq!(runs.get(), 2, "a disposed effect never runs");
    assert_eq!(s.with(|v| *v), 2, "the runtime is usable");
    drop(held);
}

/// A computed disposes the scope that owns it during its own recompute:
/// the read that ran it gets the disposed-handle fault naming where the
/// computed was made, and the runtime stays usable.
#[test]
fn class_3_a_computed_disposed_during_its_recompute() {
    let s = Signal::new(0_i32);
    let scope = Scope::new();
    let held = Rc::new(Cell::new(Some(scope)));
    let h = Rc::clone(&held);
    let c = scope.run(|| {
        Computed::new(move || {
            let v = s.get();
            if v == 1
                && let Some(own) = h.take()
            {
                own.dispose();
            }
            v * 3
        })
    });
    assert_eq!(c.get(), 0);
    s.set(1);
    let got = catch_unwind(AssertUnwindSafe(|| c.get()));
    assert!(!scope.is_alive());
    assert!(!c.is_alive(), "the computed went with its scope");
    // Pinned: the read that disposed it is told the computed is gone.
    let Err(payload) = got else {
        panic!("a read of a computed its own recompute disposed is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("this computed was disposed") && message.contains("mono_erasure.rs"),
        "the disposed fault names the computed: {message}"
    );
    s.set(2);
    assert_eq!(s.with(|v| *v), 2, "the runtime is usable");
    drop(held);
}

// ── Claim 9: a refused cleanup is dropped outside the runtime's borrow ────

/// Writes its signal as it drops: app code in a capture's destructor.
struct WriteOnDrop(Signal<u32>);

impl Drop for WriteOnDrop {
    fn drop(&mut self) {
        self.0.set(7);
    }
}

/// Reads its signal as it drops.
struct ReadOnDrop(Signal<u32>, Rc<Cell<u32>>);

impl Drop for ReadOnDrop {
    fn drop(&mut self) {
        self.1.set(self.0.get_untracked());
    }
}

/// `on_cleanup` with no owner running is refused, and the closure is dropped
/// once the runtime is let go: a capture whose destructor writes a signal
/// writes it, with no panic.
#[test]
fn claim_9_a_refused_cleanup_whose_capture_writes_on_drop() {
    let s = Signal::new(0_u32);
    let capture = WriteOnDrop(s);
    let out = catch_unwind(AssertUnwindSafe(|| {
        on_cleanup(move || drop(capture));
    }));
    assert!(out.is_ok(), "dropping a refused cleanup panicked");
    assert_eq!(s.get_untracked(), 7, "the capture's destructor wrote the signal");
    s.dispose();
}

/// The same, a capture whose destructor reads a signal.
#[test]
fn claim_9_a_refused_cleanup_whose_capture_reads_on_drop() {
    let s = Signal::new(7_u32);
    let seen = Rc::new(Cell::new(0_u32));
    let capture = ReadOnDrop(s, Rc::clone(&seen));
    let out = catch_unwind(AssertUnwindSafe(|| {
        on_cleanup(move || drop(capture));
    }));
    assert!(out.is_ok(), "dropping a refused cleanup panicked");
    assert_eq!(seen.get(), 7, "the capture's destructor read the signal");
    s.dispose();
}
