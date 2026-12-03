//! Shrunk counterexamples the ephyra properties found, each a plain test
//! that fails on the code it was found on. Each is `#[ignore]`d with the
//! issue it was filed as (`docs/issues.tsv`, task EPHYRA) so the suite stays
//! green until the owner fixes it; run them with `cargo test -p gui-pbt
//! --test repros -- --ignored`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use gui::reactive::{Computed, Effect, Scope, Signal};

/// Found by `reactive_graph`: `[NewComputed(c = (s + s) % 6, panics on
/// 4), NewEffect(reads s, then c when s is odd), Set(s, 5)]`.
///
/// The docs (and `a_panicking_computed_computes_again_when_read`) say a
/// computed that panicked computes again when read. Here it panicked inside
/// an effect's run, and a later read returns the value it held before the
/// write, 0, which no recompute gives.
#[test]
#[ignore = "issue: a computed that panicked inside an effect's run answers its stale value to the next read"]
fn a_computed_that_panicked_in_an_effect_does_not_answer_a_stale_value() {
    let scope = Scope::new();
    let (s, c) = scope.run(|| {
        let s = Signal::new(0_i64);
        let c = Computed::new(move || {
            let v = (s.get() + s.get()).rem_euclid(6);
            assert!(v != 4, "app code panicked on {v}");
            v
        });
        (s, c)
    });
    assert_eq!(c.get(), 0);
    scope.run(|| {
        Effect::new(move || {
            if s.get() % 2 == 1 {
                c.get();
            }
        });
    });
    let write = catch_unwind(AssertUnwindSafe(|| s.set(5)));
    assert!(write.is_err(), "the effect's panic is raised again after the flush");
    let read = catch_unwind(AssertUnwindSafe(|| c.get()));
    assert!(
        read.is_err(),
        "c is (5 + 5) % 6 = 4, which panics; it answered {read:?}"
    );
    scope.dispose();
}

/// Found by `reactive_graph` and `reactive_graph_no_panics`:
/// `[Trigger(s), NewEffect(reads s), Batch([s = 1, s = 0])]`.
///
/// "A value written and written back in a batch wakes nothing" (the
/// reactive core's own test of that name; `Signal::set`'s docs: what read it
/// runs only if the value differs "at the end of a batch, from what it held
/// before it"). A `trigger` made while nothing read the signal is never
/// consumed: `Signal::trigger` sets `Slot::forced`, which only
/// `signal::changed` clears, and that runs only when a reader checks. The
/// flag survives until a later write-back, which then wakes the effect.
#[test]
#[ignore = "issue: a trigger made while a signal has no reader stays pending and wakes a later written-back batch"]
fn a_trigger_with_no_reader_does_not_wake_a_later_written_back_batch() {
    use std::cell::Cell;
    use std::rc::Rc;
    let scope = Scope::new();
    let s = scope.run(|| Signal::new(0_i64));
    s.trigger();
    let runs = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&runs);
    scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
    });
    assert_eq!(runs.get(), 1);
    gui::reactive::batch(|| {
        s.set(1);
        s.set(0);
    });
    assert_eq!(runs.get(), 1, "the batch wrote 0 back: nothing changed");
    scope.dispose();
}

/// The same with the effect subscribed before the trigger (found by the
/// long run, seed 11: `[NewEffect(reads s), Trigger(s), Batch([s = 1, s =
/// 0])]`): the trigger runs the effect but the flag is still not consumed,
/// so the written-back batch runs it a third time.
#[test]
#[ignore = "issue: a trigger's forced flag is not consumed by a reader it wakes directly; a later written-back batch runs it again"]
fn a_trigger_that_woke_its_reader_does_not_wake_a_later_written_back_batch() {
    use std::cell::Cell;
    use std::rc::Rc;
    let scope = Scope::new();
    let s = scope.run(|| Signal::new(0_i64));
    let runs = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&runs);
    scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
    });
    s.trigger();
    assert_eq!(runs.get(), 2, "the trigger runs the effect");
    gui::reactive::batch(|| {
        s.set(1);
        s.set(0);
    });
    assert_eq!(runs.get(), 2, "the batch wrote 0 back: nothing changed");
    scope.dispose();
}

/// Found reading `InputLog::parse` while writing `input_log_round_trip`
/// (whose source stays one line, as recorders write it), confirmed here:
/// `InputLog::write` says the text is one "which `Self::parse` reads back
/// the same"; `header_text` writes one `source` line per line of the
/// source, and `parse` joins them with a space (and trims each line), so a
/// two-line source reads back as one line.
#[test]
#[ignore = "issue: a multi-line input-log source reads back joined with spaces"]
fn a_two_line_source_reads_back_the_same() {
    use gui::compositor::input_log::{Header, InputLog, Platform};
    let log = InputLog {
        header: Header {
            platform: Platform::Other,
            size: (100, 100),
            scale: 1.0,
            source: "recorded on a\nsynthesized from b".to_owned(),
        },
        events: Vec::new(),
        observed: Vec::new(),
        field: None,
    };
    let back = InputLog::parse(&log.write()).map(|l| l.header.source);
    assert_eq!(back.as_deref(), Ok("recorded on a\nsynthesized from b"));
}

/// Found by `selection_model`: `[Select(0, 1), Splice(1, 0, 1)]`.
///
/// `Selection::splice` docs: rows `at..at + removed` "were replaced by
/// `inserted` new ones, not selected; rows after them move". With
/// `removed == 0`, a selected range that ends exactly at `at` has its
/// (exclusive) end shifted by `inserted` (`shift` moves every value
/// `>= at + removed`), so the inserted rows join the selection.
#[test]
#[ignore = "issue: Selection::splice selects rows inserted right after a selected range"]
fn rows_inserted_right_after_a_selected_range_are_not_selected() {
    let mut sel = gui::list::Selection::new();
    sel.select(0..1);
    sel.splice(1, 0, 1);
    assert!(sel.contains(0), "row 0 stays selected");
    assert!(!sel.contains(1), "the inserted row 1 is not selected: {sel:?}");
    assert_eq!(sel.count(10), 1);
}

/// The same defect without an effect: the second read of a computed whose
/// first read panicked answers the value from before the write.
/// Root cause (read, not fixed): `update_computed` sets the node's flags to
/// `MUTABLE | RECURSED_CHECK`; the panic unwinds through `RunGuard::drop`,
/// which clears `RECURSED_CHECK` only, so the node is left neither `DIRTY`
/// nor `NONE` and `refresh_computed` serves the cell's old value
/// (`crates/gui/src/reactive/runtime.rs`, `update_computed`,
/// `RunGuard::drop`, `refresh_computed`).
#[test]
#[ignore = "issue: a computed that panicked inside an effect's run answers its stale value to the next read"]
fn a_computed_read_again_after_its_panic_does_not_answer_a_stale_value() {
    let scope = Scope::new();
    let (s, c) = scope.run(|| {
        let s = Signal::new(0_i64);
        let c = Computed::new(move || {
            let v = s.get();
            assert!(v != 1, "app code panicked on {v}");
            v * 10
        });
        (s, c)
    });
    assert_eq!(c.get(), 0);
    s.set(1);
    assert!(
        catch_unwind(AssertUnwindSafe(|| c.get())).is_err(),
        "the first read panics"
    );
    let again = catch_unwind(AssertUnwindSafe(|| c.get()));
    assert!(again.is_err(), "s is 1, so c panics again; it answered {again:?}");
    scope.dispose();
}
