# K4e round 3 verification

**PASS** for the five requested round-two findings. The six public-API probes ran against the current checkout with `GUI_COLD_CHECK=1`. The partial-reveal finding includes a panic-retry probe. The owner probe now asserts that each replacement is visible and has a different ID.

| Round-two finding | Result | Observed behavior |
|---|---|---|
| Replaced component owner | FIXED | The hidden in-flow child, visible deferred child, and visible in-flow control each received a fresh ID. The deferred case reused slot 2 with generation 2. |
| Keyed deferred layers exchanged IDs on reorder | FIXED | Key 1 kept its ID when its layer moved behind key 2. |
| Partial reveal dropped descendant IDs | FIXED | Revealing the inner node one pass after the outer node preserved the text ID. Retrying a panicked layout with the ancestor hidden also preserved it on reveal. |
| Layer inside a hidden ancestor lost its ID | FIXED | Toggling display on the declaring ancestor preserved its deferred text child's ID. |
| Cold check accepted exchanged IDs | CHANGED | The checked Scenario passed both frames and the independent across-frame key-to-ID assertion. A separate declaration-based referee now owns temporal identity. |

For the last row, the original public repro exercises the correct implementation. For the negative control, the existing [positional-layer fault run](k4e-r3-revert-c.log) records the referee rejecting the exchange with “a node declared since it was shown with n2.1 shows n1.1” for key 2. That fault run was inspected, not repeated in this read-only pass.

Failure classes exercised were 1 (partial unwind), 7 (nesting), 8 (identity across change), and 11 (referee independence).

Command: `GUI_COLD_CHECK=1 CARGO_BUILD_JOBS=4 cargo test --locked -p gui --test repro_codexk4e3v -- --test-threads=1 --nocapture`.

```text
running 6 tests
test cold_keyed_layers ... ok
test layer_in_hidden_ancestor ... ok
test panic_retry_hidden_ancestor ...
thread 'panic_retry_hidden_ancestor' (1545232) panicked at crates/gui/tests/repro_codexk4e3v.rs:76:88:
binding
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
ok
test reorder_keyed_layers ... ok
test replaced_owner ... mode 0 old n2.1 new Some(n4.1)
mode 1 old n2.1 new Some(n2.2)
mode 2 old n2.1 new Some(n4.1)
ok
test show_ancestor_while_inner_stays_hidden ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
```

The binding panic above was intentionally injected and caught. The temporary integration fixture was removed after the run.
