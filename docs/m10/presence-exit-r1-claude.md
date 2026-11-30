# PRESENCE-EXIT r1: Claude review (reviewer subagent, 2026-11-30)

**FAIL.** One IMPORTANT finding, in class 4 (teardown order).

## IMPORTANT 1: a stage listener changes cleanup order, even for rows without one (architectural)

**Code path**
- `control.rs` `finish_row` (about line 1368) freezes a removed row that has an `on_stage` listener and marks its scopes `after_stage`.
- `component.rs` `Leaving::end_before_layout` (about line 2255) disposes the scopes that have no listener before layout and keeps the rest.
- `app.rs:1036` queues the disposal of the kept scopes as an after-layout hook, behind hooks that were already queued.

**Effect**
- On a `dynamic_view` key change A→B, where A has a listener and no animation, A's `on_unmounted` runs after B's `on_mounted`.
- Clearing two `each` rows where only one has a listener reverses the order of their cleanups.
- Order now depends on whether a listener exists, not on the tree.

**Root cause:** stage delivery is kept alive by moving part of the leaving list's disposal after layout. The stages should instead be delivered before the single disposal.

**Check**

| Case | Expected | Got | Result |
|---|---|---|---|
| `key_change(false)` | ["A cleanup", "B mounted"] | ["A cleanup", "B mounted"] | ok |
| `key_change(true)` | ["A cleanup", "B mounted"] | ["B mounted", "A cleanup"] | FAILED |
| `rows_cleared(None)` | ["row 1 cleanup", "row 0 cleanup"] | ["row 1 cleanup", "row 0 cleanup"] | ok |
| `rows_cleared(Some(1))` | ["row 1 cleanup", "row 0 cleanup"] | ["row 0 cleanup", "row 1 cleanup"] | FAILED |

The results are the same plain and with `GUI_COLD_CHECK=1`.

## NIT

- `reports_stages` walks each removed row's subtree. The cost is linear, so it does not break class 13.
- The seeded generator covers only `show`, with one owner and four seeds. It has no `dynamic_view` or `each` edits.

## Passed probes

- Nested run-once components under `show` and `each`, with and without animation, report `[Exiting, Exited]`.
- Reviving mid-exit and then closing again on `show`, `dynamic_view` and `each` keeps the instance: one setup.

## Runs

- `presence_exit`: 13/13 plain and cold.
- `k4d_gate`: 9/9 plain and cold.
- `dispatch_kinds`: 5/5 plain.
- `blocks presence`: 1/1 plain.

## Classes probed

1, 3, 4, 7, 8, 11, 13, 15, 19.
