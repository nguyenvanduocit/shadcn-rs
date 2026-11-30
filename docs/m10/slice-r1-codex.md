# SLICE round 1 independent Codex review

**FAIL. One IMPORTANT finding.**

## IMPORTANT — a late write through a disposed run-once model panics

Class **systemic**, failure class 3 (disposal and late answers). Both tabs and select use this shared binding adapter. The caller can keep its model alive while the child that bound it has already unmounted.

**Root cause.** The write guard checks the lifetime of the displayed value. The component owns a different signal containing the write destination and callback.

1. In `crates/gui/src/component/once.rs:87`, a model bind uses the caller’s signal as `shown`. Line 93 allocates `write` in the current component scope.
2. `crates/gui/src/reactive/scope.rs:64` disposes the child scope and its write signal. The parent’s signal survives.
3. A late `set(2)` passes the liveness and equality check at `crates/gui/src/component/once.rs:131`. Line 136 reads the disposed write signal. The slot lookup at `crates/gui/src/reactive/signal.rs:213` calls the panic at `crates/gui/src/reactive/runtime.rs:735`.

**Repro.** A parent owns value 1. Its child binds the value, goes away, and a late answer tries to write 2. The write should return with the parent still at 1. The call panics before the assertion.

```rust
use gui::component::once::use_model;
use gui::reactive::Scope;
use gui::{Bind, Signal};

#[test]
fn a_late_model_write_after_unmount_is_dropped() {
    let app = Scope::new();
    app.run(|| {
        let value = Signal::new(1_u32);
        let part = Scope::new();
        let answer = part.run(|| use_model(Bind::model(value)));
        part.dispose();
        answer.set(2);
        assert_eq!(value.get_untracked(), 1);
    });
    app.dispose();
}
```

Observed with `cargo test -p gui --test repro_cx1` (exit 101).

```text
running 1 test
test a_late_model_write_after_unmount_is_dropped ... FAILED

---- a_late_model_write_after_unmount_is_dropped stdout ----

thread 'a_late_model_write_after_unmount_is_dropped' (13317189) panicked at crates/gui/src/reactive/runtime.rs:735:5:
this signal was disposed (its owner scope ended); it was created at crates/gui/tests/repro_cx1.rs:11:34
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Test coverage

- **NIT (minor).** `crates/shadcn/tests/slice.rs:520` accepts zero rebuilt rows on every ArrowDown. Line 524 checks for visible row text without checking its highlight. Assert the highlighted option after each key to catch a disconnected keyboard handler.
- **NIT (minor).** `crates/primitives/tests/slice.rs:267` writes true to an already-open select in the pick callback. The assertion at line 276 accepts zero layers when the model ends false. Assert that the select was closed when the callback requested the reopen and that one layer remains after settlement.

The following passed both plain and with `GUI_COLD_CHECK=1`: shadcn `slice` (16), `initially_open` (32), `parts_need_roots` (77), primitives `slice` (7), `structure` filtered to `tabs_` (12), `laid_out_alloc` (1), and gui `component::slice_tests` (3) and `component::once` (3). The allocation target counts tabs watcher work. Idle open-select allocations, multi-select input, closed-trigger typeahead, and panic in the open-change callback have no independent runtime result in this review. Workspace-wide build, fmt and clippy were outside the narrow test run.

The temporary repro file was deleted.

## r2 verify

**PASS.** All three round-one findings are fixed. Each targeted test exited 0 both plain and with `GUI_COLD_CHECK=1`.

| Round-one finding | Verdict | Verified behavior |
| --- | --- | --- |
| IMPORTANT — late model write | FIXED | The original repro disposed the child and called `set(2)`. The call returned and the parent still held 1. The guard checks both the binding and its source at `crates/gui/src/component/once.rs:106`. |
| NIT — command ArrowDown assertion | FIXED | Each of five keypresses advances the accessibility active descendant to the expected option, positions 2 through 6. Each step rebuilds at most two rows. See `crates/shadcn/tests/slice.rs:524`. |
| NIT — select re-entry assertion | FIXED | The value callback observes the list closed and reopens it. After settlement the value is cherry, the model is open and exactly one layer remains. See `crates/primitives/tests/slice.rs:268` and line 278. |

Both modes produced these test output lines. Each command ran one test.

```text
test a_late_model_write_after_unmount_is_dropped ... ok
test a_highlight_move_in_a_million_row_command_builds_two_rows ... ok
test an_on_change_that_reopens_the_list ... ok
```

The round-two copy of `crates/gui/tests/repro_cx1.rs` was deleted after both runs.
