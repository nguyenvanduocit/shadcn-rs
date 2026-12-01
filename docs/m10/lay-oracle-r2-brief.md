# LAY-ORACLE round 2: a live layout that differs from cold after a position switch (issue 244, engine lane)

Round 1 passed both reviews and is committed (787d97ec). Claude's review found a separate bug where the live layout differs from a cold rebuild. That breaks the cold-check invariant, so it goes on the release path in this task.

## The bug (Claude, LAY-ORACLE r1)

**Case.** A box already contains a positioned descendant, then switches its own `position` between static and absolute. Its parent is a Block or Grid container; a Flex parent is fine. The live layout keeps the box in flow: the root is 300×40 live against 40×20 cold.

**Path.**
- `finish_settle` decides whether a box joined or left its containing block's out-of-flow list by comparing `had_oof != self.oof` (`layout/engine/mod.rs` ~1323–1327, and `goes_up` ~1350).
- But `Node::oof` also means "contains a positioned box". So it stays true through the switch, and `goes_up` is false.
- The parent gets only `children == Outer` and takes the verify path (~1370–1375). It keeps its item memo (`self.stack` or `self.grid`), which is cleared only when its own style or content changes (~1340–1344).
- Telling the parent `content = true` makes the case pass. The plain `settle` path and the indexed `settle_child` path (`patch.rs:811`) fail the same way.

**Repros.**
- Fixed tree: `root (flex, relative) > block > P (block|grid, relative) > B (flex column) > [leaf 300, absolute leaf]`. Switch B from Static to Absolute.
- A seeded generator with nested absolute boxes, overflow containers and box-style edits, judged against a cold rebuild, fails on 39–40 of 400 seeds. The Taffy oracle generators never reach this case.

**Classes:** 7, 9 and 26. "Has a positioned descendant" is being used to decide "is itself out of flow", which is two judgements in one flag.

## Do

1. **Red first.** Rebuild the fixed-tree repro and the seeded generator as tests. Add the generator to the layout generators permanently: nested absolute boxes, overflow, and box-style edits including position switches, with the referee a cold rebuild. Show it fails at its seeds.
2. **Root fix.** Split the two meanings: "this box is out of flow" and "this subtree contains out-of-flow boxes". A switch of the box's own position must notify its parent as a membership change, and drop the parent's item memo for that child. Do this in both `settle` and `settle_child`. Don't fix it by clearing memos broadly: the 117 layout counters must stay identical apart from the edited case.
3. **Sweep the other users of `oof`** for the same conflation, and list each one in the report.
4. Show that a broken variant, with the old comparison put back, fails the new generator.
5. **NITs from round 1:**
   - the new 240 generator step runs only in `flex_wrap`, with one schedule; extend it to the other oracle files and schedules where cheap;
   - `take_for_layer_patch` adds one `Box` per held layer; measure it with a layer case, and remove it if it is avoidable.

## Run

- The new generator: 400 seeds or more, plain and with `GUI_COLD_CHECK=1`.
- All 5 oracle files and `cargo test -p gui --lib layout`, plain and cold.
- `score.py --measure`: counters identical.
- `tools/check.sh`.

Add a "Round 2" section to `docs/m10/lay-oracle-r1-report.md`. Don't commit.
