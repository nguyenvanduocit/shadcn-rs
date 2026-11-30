# LAY-DIRTY brief (orchestrator, 2026-11-30)

This is an engine-lane task (D112), cap 3. The architect owns the contract (D127, D129, the ADR-0042 amendments).

**Goal.** An edit to one row of a container with N children costs the same at N = 100, 1,000 and 10,000, counted as calls into rows *and* scans of the children vector (`layout_scan`, `Stats.scanned`). Today dirty-child discovery is O(N) per edit. This is the last per-row cost in layout before RELEASE: "no per-row work in a long list".

**Invariant.** Each layout step equals a cold rebuild. The overflow referee and the typed-layout generator judge this.

**Target workload.**
- The `overflow_measure` cases, plus the GATE repro (issue 145).
- An edit to one row in a 10,000-row column, for both a width-changing and an equal-width rename.

## Work: issue 150, per D127

Build a per-parent changed-child index list:
- `settle` takes indices, not a fold over all children (`layout/mod.rs` around 977-990).
- The count, float and out-of-flow summaries update by delta.
- `relayout` and the failed-verify sweep run from the index list, not filter-and-sweep over all children (`mod.rs` around 1215-1230).
- `patch_children` touches only the changed kids (`patch.rs` around 660-680).
- The list is cleared on a structural change and on unwind after a panic (class 1).

**Issue 154: re-place a single out-of-flow box (D129 rule 4).**
- When an out-of-flow box's own size or static position changes, re-place only that box from its stored static position, as in Blink's simplified layout (`layout_object.cc:1704-1708`, `simplified_layout_algorithm.h:20-36`).
- Do not copy over every child.
- Acceptance: the out-of-flow size-change case in `overflow_measure` is equal across n.

**Issue 151 (minor, optional).** Fuse the verify-parent handoff, from 4/2 to 3/2. Do it only if the rework makes it free; otherwise leave it open with a note.

## Acceptance

- `layout_scan`, `layout_calls`, `layout_misses` and `overflow_walk` are equal at n = 100 / 1k / 10k for every `overflow_measure` case and the GATE repro.
- The D128 budgets still hold: an in-box rename is at most 4 calls / 2 misses, and an equal-width rename at most 2 / 1.
- The `score.py --measure` rows for overflow and slice do not rise. `layout_scan` should drop.

**Failure classes.** Write red tests for classes 1 (a panic mid-settle leaves the index list clean), 13 (cost independent of N) and 18, and show they fail first.

**Generator.** Extend the typed-layout or overflow generator with a "reorder + edit in one pass" step, and with edits on the same row twice in one settle, judged against a cold rebuild. Show that a broken variant (an index left stale after a reorder) is caught.

**Peer research.** Write `docs/research-2026-11-30-lay-dirty.md`, using `refx peers` and areas layout. Cover how Blink (child dirty bits plus `NeedsLayout` propagation, `LayoutBox::ChildNeedsLayout`), Taffy (cache per node) and Flutter (`_relayoutBoundary`, dirty node lists sorted by depth) find dirty children, and where each breaks. Name the gap we fill.

## Claims and rules

**Claims.**
- `crates/gui/src/layout/mod.rs`
- `crates/gui/src/layout/patch.rs`
- `crates/gui/tests/overflow_measure.rs`
- `crates/gui/tests/lay_dirty.rs` (new)
- the research note
- `docs/m10/lay-dirty-r1-report.md`

Ask me before touching any other file, such as `layout/engine/*` or the referee.

**Rules.**
- Edit with Edit/Write only, in the shared tree on master.
- Run only what you touched, plain and with `GUI_COLD_CHECK=1`:
  - `overflow_measure` (release, `--ignored`, per tools/measures.txt);
  - `cargo test --locked -p gui --lib layout`;
  - the new tests.
- Then run `python3 tools/score.py --measure`.
- PORT-overlay and PORT-menu are editing shadcn and primitives at the same time. A shadcn build break in their files is not yours to fix; note it.
- Do not commit. Write the report, then reply in a few lines.
