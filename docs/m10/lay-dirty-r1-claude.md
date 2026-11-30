# LAY-DIRTY round 1 · Claude · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro file `crates/gui/tests/repro_claude.rs`.

No IMPORTANT findings.

## Runs

- `lay_dirty` and `typed_layout`, plain: 64 passed.
- `--lib layout`, plain and cold: 174 passed each time.
- Release `overflow_measure`: 4 passed. Each row is equal at n = 100 / 1k / 10k. Budgets hold: in-box rename 4/2, equal-width rename 2/1.

## Repros

1. **Positioned re-placement**, with a relative containing block and with the initial containing block. Cases: an inset moved past the container and back, wide then narrow, percent width, and the static-position cut moved together with a size or inset change. All are cold-equal, including overflow rects, and counts are equal across n. The exception is a change to the source block's own height, which moves the N following siblings: allowed O(N).
2. **One-row edit by container kind**: typed column, typed row with `fill`, flex column, block, grid, baseline-aligned rows and wrapped rows. All are cold-equal, and `layout_scan` stays at 4. Grid is the exception (see out-of-scope).
3. **Mounted `LayoutTree`, n = 200 / 2000**: two adjacent rows edited in one frame, a row nested three levels deep, then a parent `gap` change. All are cold-equal, and row-only edits scan 6–12 slots at both sizes.
4. **A panic part-way through the walk**: the next pass is cold-equal. The next single edit scans 6 slots with 3 calls / 2 misses at both n.

## NITs

- No generator or broken-variant test covers the mounted patch-side index:
  - `Extra::patch_slots`;
  - `mark` (`layout/mod.rs:1460-1480`);
  - `walk_direct` (`patch.rs:709-755`).
- The `positioned_size_change` measure workload was redefined, so its score row is not comparable with earlier rows.
- A typed row with a `fill` sibling costs 5/3 for an in-box rename. That is constant in n but above 4/2.

## Out of scope (filed, owner RELEASE)

An in-box rename in a CSS grid of N rows reruns track sizing over every item: 415 / 4015 / 40015 `layout_calls`. Misses and scan stay constant.

Classes probed: 1, 3, 9, 11, 13, 18.
