# LAY-DIRTY r2: fix brief (orchestrator, 2026-11-30)

Round 1 was split:
- Codex: FAIL, 2 IMPORTANT (`docs/m10/lay-dirty-r1-codex.md`).
- Claude: PASS, with NITs (`docs/m10/lay-dirty-r1-claude.md`).

This is an engine-lane task, cap 3, now in round 2. Fix each item at the root, and give each fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. A positioned grid item stays in its old column (Codex 1; classes 9 and 18)

**Code path.**
- `engine/mod.rs:820` leaves grid placement out of the style comparison.
- `:1315` lets the edit bypass the grid algorithm.
- `:1584` reuses the area computed for the old line.

**Fix.** Any style field that decides an out-of-flow box's containing area joins the comparison and forces a re-placement. That covers grid row and column placement, and any other such field you find; audit them all, not just grid lines.

**Test.** Codex's check, and a seeded generator step that changes grid placement on a positioned child.

## 2. One offstage sibling turns discovery back into O(N) (Codex 2, class 13)

**Code path.**
- `patch.rs:415` disables direct indexing for the whole parent when any child is offstage.
- Then `:218`, `:788` and `:400` walk and sum all children.

**Fix.** Offstage children keep their slot in the index, so one changed leaf touches only its own slot. Only a real change to membership or sibling geometry may fall back.

**Test.** Codex's check: 303 / 3,003 / 30,003 scanned slots must become equal across n.

## 3. Generator for the mounted patch-side index (Claude NIT, required)

The patch-side index has no generator coverage:
- `Extra::patch_slots`;
- `mark` (`layout/mod.rs:1460-1480`);
- `walk_direct` (`patch.rs:709-755`).

Add a mounted seeded generator step that does row binding edits mixed with reorder, offstage toggles and insert/remove. Judge it against a fresh `LayoutTree`, and show that a broken variant (a dropped or stale patch slot) is caught.

## Notes

- Say in the report that the `positioned_size_change` score row is redefined.
- The typed row with `fill` at 5/3 is a NIT. Fix it only if it is free.
- Grid track sizing being O(N) is filed with RELEASE and is out of scope.

## Rules

- Run `cargo check -q --locked -p gui` after every edit, and keep the tree compiling.
- Leave TAB-AFTER-REF's three `layout/mod.rs` sites alone.
- Run only what you touched, plain and cold:
  - `lay_dirty`, `typed_layout`, `--lib layout`;
  - `overflow_measure` (release).
- Then run `python3 tools/score.py --measure`.
- Don't commit.
- Add a "Round 2" section to the report, then reply.
