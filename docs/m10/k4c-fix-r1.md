# [guard:K4c r1] K4c fix, round 1 (cap 3)

Both reviews FAILED. Full reports:
- Codex: /tmp/m10/k4c-codex-r1.md (4 findings).
- Opus: quoted below (2 findings).

All six were reproduced in a test run.

FIRST STEP: make every repro a permanent test in list/virtual_list/windowed/tests.rs and show it failing.

## Root cause shared by most findings: the `each` source depends on state that is not behind its version
`ListState::slots` reads plain fields that change without bumping `version`, and `take` treats a plan as taken by Rc identity. Specifically:
- `focused` is read untracked;
- `focus_row`, `active` and the built pins are plain fields;
- an equal plan is not re-taken after the built state was reset.

Fixing these one site at a time is enumeration. Close the class instead:
- Every input the plan reads is either tracked (a signal or the list's version) or derived inside the plan.
- Any write to list state that affects the plan goes through one method that bumps the version. Make the fields private behind it.
- The plan's "taken" state compares content or a generation, not Rc identity, so any reset of `Built` is followed by a re-take.
- Add a test that fails if a new plan input is added without being tracked, if feasible: for example a debug assertion that recomputing the plan at layout gives the same plan the source produced. That doubles as the referee for this class.

## Findings (repros)
1. **Opus 1 (architectural).** An identity reorder on a followed list at its end loses the focused pinned row.
   - Path: `Follow::apply` (virtual_list.rs:801-808) resets `Built` and does not call `ask` when `wants_end`. `keep_plan` keeps the equal Rc, and `take`'s ptr_eq does nothing. `laid_out` then finds no focus and clears `focus_row`.
   - Repro `identity_reorder_at_followed_end_keeps_pinned_focus`: 1,000 rows, follow_tail, focus row 3, scroll_to_end, `reorder(1000, Some)`. Expect focus kept. Control: the same reorder away from the end passes.
   - The cold check misses it because the fork shares `planned`/`taken`, so fix fork isolation of `taken` too.
2. **Opus 2 (systemic).** Focus is read untracked in `noted_focus` (:1741), so a row at the window edge gaining focus never pins its `keep_around_focus` neighbours. Live and cold diverge, and the structural referee fires under GUI_COLD_CHECK=1.
   - Repro `focus_at_window_edge_with_neighbours`: keep_around_focus(2), 10M rows, scroll_to_row(5000), focus row 4983. Expect pinned [4981, 4982].
3. **Codex 1 (systemic).** A large splice drops the focused pinned row.
   - Path: the splice adjusts the anchor (virtual_list.rs:1917) but not the focused position. The lookup uses stale built pins (:1759), and the fallback searches only ±512 rows (:1790).
   - Fix: carry the splice mapping into focused-row resolution, and resolve by key without a window limit where the key function allows it. Otherwise record the focused row's key-to-index mapping through splices.
   - Repro `pinned_focus_large_splice`: 10k rows, focus key 3, jump to 5000, then `splice(0,0,1000)` with keys `i.wrapping_sub(1000)`. Expect focused Some(1003).
4. **Codex 2 (systemic).** `set_active` (virtual_list.rs:1678) writes a plain field without bumping the version, so the active row is never mounted.
   - Repro `changing_active_alone`: `set_active(Some(900))`, settle. Expect 900 built.
5. **Codex 3 (systemic).** Focus resolution with duplicate keys picks the first occurrence (virtual_list.rs:1008, 2087).
   - Fix: resolve the focused child by its mounted occurrence or its position among the actual layout children, including pins.
   - Repro `duplicate_inside_window_focus`: rows 3 and 4 share a key, focus the handle at index 4. Expect Some(4).
6. **Codex 4 (architectural).** ADR-0026:297-298 requires a debug diagnostic for duplicate keys outside the window, and none exists.
   - Fix: a debug-only whole-source duplicate check. Its cost is accounted separately from the release wheel budget: debug only, run when the source's row count or rev changes, not every frame. If 10M rows makes this unreasonable, propose a bounded alternative to the architect: `guard.py propose architecture ... --as engineer`.
   - Repro `duplicate_outside_window`: 10k rows, the last row repeats key 9998. Expect 1 report.

## Out of scope, already filed
- Debug heap growth, which is the same on both paths.
- view.rs:65 thread-per-request, which should use gui::spawn; K4g filed it. Do it here only if trivial.

## Paths, rules
- Your claim is crates/gui/src/list and tests/windowed_list.rs.
- K4g changed two lines in list/view.rs (`.ok()` on `send`), granted under D029. Keep them.
- gui may not compile at times because of K4e's NodeId work. If it blocks you for more than about 10 minutes, tell me.
- Edit only with Edit/Write. No git writes. CARGO_BUILD_JOBS=4, one cargo command at a time.

## Checks
- fmt (your files);
- clippy --workspace --all-targets -D warnings;
- gui lib list:: and component::, plain and with GUI_COLD_CHECK=1;
- windowed_list in release, perf against round 0's numbers;
- primitives select/listbox;
- revert proofs for the class fix (version/tracking) and for findings 3 and 5.
