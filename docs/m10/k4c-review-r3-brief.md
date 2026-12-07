# [guard:K4c r3] Review brief: K4c round 3

Rules, claims and hunt areas are as in /tmp/m10/k4c-review-r1-brief.md, and the round-1 changes are in /tmp/m10/k4c-review-r2-brief.md. Read both. Repro files go in crates/gui/tests/repro_k4c3_<you>.rs and are deleted after the run. If gui fails to compile because of other agents' work, use a cached lib and say so.

## Changes in round 2 (brief: /tmp/m10/k4c-fix-r2.md; decision D033 in ADR-0026:297-305)
- **A.** The duplicate-key check is a debug-only effect owned by the list. It is created in `virtual_each_in` (windowed.rs:287) and runs as `check_keys` (:188).
  - It reads rows() and key(i) with tracking, so it reruns on any change but never on scroll.
  - It reads the window's keys untracked, by computing the plan the source would build.
  - It is capped at 2^20 rows and sends one report above that cap.
  - In release builds it is compiled out.
- **B.** `planned_at` (virtual_list.rs:377) records the version each plan was built at. `check_pins` (:2364) compares only when that version is current.
- **C.** `forget_built` (:422) requires a `FocusNow`, which only `focus_now()` (:2118) produces. That function resolves the current focus among the built rows before they are dropped. Splice maps it with `spliced_row` (:408). Reorder uses the same path.
- New tests: windowed/tests.rs:793-920, plus `the_whole_source_key_check_is_a_debug_builds_alone` in tests/windowed_list.rs:231.
