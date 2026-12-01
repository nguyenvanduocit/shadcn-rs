# SNAPSHOT-READ round 1: review brief (engine lane, cap 3; this round hunts)

## Read first

- D158 in `docs/decisions.tsv`;
- `docs/m10/snapshot-read-r1-brief.md`;
- `docs/m10/snapshot-read-r1-report.md`;
- `docs/research-2026-12-01-snapshot-read.md`.

Review the diff of SNAPSHOT-READ's claims only:
- `gui/src/reactive/{mod,runtime,signal,tests}.rs`;
- `gui/src/component.rs`, `component/{control,once,slice_tests}.rs`;
- `gui/src/{lib,focus,edit}.rs`, `gui/src/engine/turn.rs`;
- `primitives/src/{dialog,menu,form,listbox}.rs`;
- `shadcn/src/{drawer,navigation_menu,dropdown_menu}.rs`;
- `primitives/tests/menus.rs`;
- `docs/failure-classes.md`.

K8, ANNOUNCE and TOAST-ALLOC are editing other files at the same time.

## Check

1. **The detector.**
   - A body read with `get` or `with` in a live run-once body (root, component, layer or row), followed by a write while that body is alive, raises a named fault with the component, the signal and the read site.
   - Reads inside bindings, controls, effects, handlers and computeds are not flagged.
   - A nested body starts fresh.
   - Unwinding or disposing removes the records.
   - Slot reuse does not inherit stale records.
   - A fork or cold frame reads nothing into the live table.
   - Hunt false positives, false negatives and leaks. Examples: a read in an owned callback entered from a body; re-entry; two owners of one signal; a write in the same turn as the read; an equal `set` that is a no-op.
2. **Cost.** Release has no cost: check that it is compiled out under `cfg(debug_assertions)`. In debug, an unrelated write skips the table through the node bit. No per-frame work.
3. **Opt-outs.** `get_untracked`, `with_untracked` and `untrack`. Each intended-snapshot site has a one-line reason, and the reason is true:
   - dialog opener focus;
   - `drawer` direction;
   - the `navigation_menu` entrance motion;
   - the form reset baselines;
   - the caret reveal in `edit.rs`;
   - `menus.rs`, now key-passed.
4. **Production fixes.**
   - `Menu::content`/`open_content`: one visibility owner per path, with 22 bindings in `menu_measure`.
   - The `keep_mounted` reopening test.
5. **Tests and generator.** The class test fails before the change. The seeded referee is independent. The broken variant, where tracked reads go through untracked, is real. The new failure class is in `docs/failure-classes.md`.
6. **Sweep completeness.** Is "zero D158 faults remaining" believable? Sample targets the report did not rerun.

## Rules

- Source is read-only.
- PoC files are named `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --lib reactive`;
  - the snapshot tests;
  - `-p primitives --test menus`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Ignore failures that come only from the ANNOUNCE Log snapshots.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/snapshot-read-r1-codex.md`.
