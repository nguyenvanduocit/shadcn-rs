# GUI-HYGIENE round 1

## Release warnings (#1130)

The macOS release build of `gui` emitted 18 diagnostics. Promoting `unused-variables` and `dead-code` to errors reproduced all 18 as a failing compiler check. The layout observer's root binding, the skipped-check count, the stored callback owner accessor and the structural referee now compile with their debug consumers. Scope freeze inspection also compiles for unit tests. The referee reads the control's name and call site from its existing description. Release controls no longer carry a duplicate of either.

```sh
SHADCN_RS_AGENT=GUI-HYGIENE cargo build --release -p gui
SHADCN_RS_AGENT=GUI-HYGIENE cargo rustc --release -p gui --lib -- -Dunused-variables -Ddead-code
```

## Randomized collection audit (#1029)

The D280 audit failed plain and cold with one extra file, `devtools.rs`. Its non-Unix authentication token uses process entropy to hash two counters in array order. There is no collection traversal. The reviewed inventory now documents that use. Replay seeding and token generation remain independent.

## Field recording cost (#1035)

Before the change, the existing 600-frame field test passed plain. With `GUI_COLD_CHECK=1`, enabling recording raised the UI thread's allocation count from 208,819 to 210,019 and its allocated bytes from 134,347,448 to 134,457,848.

`field::enter_ui` calls `clock::set_wall_epoch`, registering the forked `WALL_FROM` cell. The cold frame snapshots the registered cells and keeps undo records for them. A heap probe around the cold check alone measured 324 allocations and 217,261 bytes at frame 170 with recording off, and 326 allocations and 217,445 bytes with recording on. Initializing the wall anchor in the field-off control made both cold checks measure 326 allocations and 217,445 bytes. That accounts for the full observed difference of two allocations and 184 bytes per frame.

The field probe now measures the live turns with the pipeline and layout referees disabled. When cold checking is requested it repeats the same warm-up and workload in a fresh checked window outside the returned count. The field writer runs in both passes. Each configuration measured **619 allocations and 472,448 bytes** plain and cold. A temporary field-only allocation of one boxed `u64` per live frame made the assertion fail in both modes at exactly 1,219 allocations and 477,248 bytes. Both diagnostic edits were removed.

## Verification

Both release commands exited zero. The final release library build emitted zero warnings. All three filtered tests listed below passed plain and with `GUI_COLD_CHECK=1`. The Codex review passed with zero IMPORTANT findings. `SHADCN_RS_AGENT=GUI-HYGIENE tools/check.sh` on the seven merge paths exited zero with `check: PASS`.

## Merge paths

- `crates/gui/src/app.rs`
- `crates/gui/src/component/control.rs`
- `crates/gui/src/engine/turn.rs`
- `crates/gui/src/layout/write.rs`
- `crates/gui/src/reactive/scope.rs`
- `crates/gui/tests/field_determinism.rs`
- `docs/m10/gui-hygiene-handoff.md`

contract-tests: cargo rustc --release -p gui --lib -- -Dunused-variables -Ddead-code; field_determinism::randomized_collections_are_in_the_order_audit; field_log::field_off_costs_nothing_and_field_on_adds_no_steady_frame_allocations; component::control::tests::the_referee_fails_on_each_break_and_passes_once_reverted
