# [guard:K4c r1] Review brief: K4c, the virtual list as a windowed keyed `each`

Code review of a Rust UI toolkit (nothing security related). Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. K4c is mostly in commit 38e0cf4 (crates/gui/src/list/), plus later working-tree changes. Read AGENTS.md, docs/adr/0026-a-component-runs-once.md, the K4c row in docs/plan-2026-11-21.md, and decisions D022 and D027 in docs/decisions.tsv.

## Rules
- Read-only. You may write one repro file, crates/gui/tests/repro_k4c_<you>.rs; delete it afterwards.
- No git writes, no cargo clean, never delete anything under target/.
- CARGO_BUILD_JOBS=4, one cargo command at a time. Other agents (K4e, K4g) build too, so wait if the guard says limit.
- Every IMPORTANT finding needs its code path (file:line) and a repro you have run. Without a run repro, mark it PLAUSIBLE.
- Tag each finding systemic / architectural / long-term / minor. Tiny numeric differences are NITs.

## Out of scope (D027, filed issues)
- The sticky placement origin and the M11 frame counters, which move to K5/L2.
- Migrating callers off the old `virtual_list`, which belongs to SLICE/S8/K8.

## Claims
- `virtual_each` / `virtual_each_in` (list/virtual_list/windowed.rs:168, :180) build the list's boxes once. Their child is `each(ListState::slots, Slot::key, view)`.
- `ListState::slots` (:116) yields, in data order: the rows pinned before the window, the window's rows, the rows pinned after it, and a trailing spacer.
- `keep_plan` (:147) stores the plan in list state and replaces it only when it differs. A cold frame keeps its own copy (`State.planned`, virtual_list.rs:370, included in parts and fork_clone).
- `ListRow` (:76) has `index()` (tracked), `key()` and `is_pinned()`. When a row's index changes, the row's binding is rewritten and the row is not remounted. Pinning switches a row's placement through bindings, without a remount (`placed`, :250).
- `noted_focus` (virtual_list.rs:1758): focus plus a jump in the same turn keeps focus.
- Acceptance:
  - Wheel scrolling costs the same at 10k and 10M rows.
  - A row-count change mounts and disposes nothing.
  - Rotating the list by one position is one move, with nothing mounted.
  - Cleanup runs exactly once.
  - Recycling a slot near the end of 10M rows gives one key for bounds, paint, hit testing and a11y, and a11y ids stay stable.
  - The focused row and the active row are kept. The anchor survives a splice above it.
  - Every step matches a cold rebuild (GUI_COLD_CHECK=1).
- Tests: crates/gui/src/list/virtual_list/windowed/tests.rs (9 tests) and crates/gui/tests/windowed_list.rs.

## Hunt for
- Keys: duplicate keys (inside and outside the window), key changes for the same data index, a pinned row that is also in the window, and the spacer with key None colliding.
- Live/cold divergence through the stored plan: keep_plan versus the cold frame's copy, and fork_clone.
- Index binding staleness after a splice or a source swap, and races between the plan and the layout hook (the plan taken once).
- Focus, active row and anchor on removal of the focused row, on a source shrinking below the window, and on a jump to the end.
- Leaks: row scopes and signals after many scrolls, measured with heap counters.
- Perf: the jump cost of +1,600 allocations against the 7,500 budget. Does any step scale with the row count?

## Report
Give a verdict, PASS or FAIL, and the findings with class, file:line, repro name and output. Write the report to /tmp/m10/k4c-<you>-r1.md.
