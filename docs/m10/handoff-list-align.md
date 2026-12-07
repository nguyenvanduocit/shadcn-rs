# Handoff: LIST-ALIGN

This is an engine-lane task with a cap of 3 rounds. It covers issue 681.

## Canonical design

The design is **D255**, as amended by **D256** and **D257** (D257 is the last section of this file, and it wins
over the Goal list below where they differ). Both are in docs/m10/handoff-list-anchor.md, under "681 bounded
alignment" and the subsection "D255 amendment (D256)". D254 still governs the single writer, the anchor write and the
deferred owner hooks.

LIST-ANCHOR has already committed the engine base: ee70c450 and 9a844852. Read its r1 to r3 reports in the same file.

## Goal

The item-aligned Select must be right on the first presented frame:

- Within 0.5 px, as long as the window-local offset stays under 2^22 px.
- Above that, within one f32 step at that offset, and still in a single presented frame.

The alignment must take at most 3 passes before the frame is presented, and must not cost per-row work in n.

Already committed but ignored: four red tests in list/virtual_list/windowed/tests.rs and placement.rs.

- Turn each of them green.
- Add the D256 boundary test, with a broken variant that the test catches.
- Add the 33,554,432 px case, asserting the one-step bound.

## Out of scope

- primitives and shadcn. SELECT-WINDOW wires `scroll_to_row_centred` into Select, and moves the scroll buttons into an
  overlay per D255.
- Coordinate work beyond 2^22 px. That is P12, issue 697.

## Process

1. Write the red tests first. They are mostly already present.
2. Implement D255 as amended: the counted scan before present, the separate alignment-pass budget, the
   `over-alignment-rounds` fault, the 1 px-per-row floor, and cutting the layer to the measured sum.
3. Extend the seeded "open at random k" generator step to include tall rows near 2^22 px.
4. Report the rows built and passes used for the reviewer's scenario at 10k and 1M rows, and the
   setup/mount/binding counts.
5. Prefix every cargo command with `SHADCN_RS_AGENT=LIST-ALIGN`. Run only filtered tests, both plain and with
   `GUI_COLD_CHECK=1`. Then run `tools/check.sh <paths>`.
6. Append an "r1 engineering report" to this file. Do not commit.

If the amended D255 still cannot be met as written, stop and report exactly where. Do not improvise another design.
(D257 narrows this sentence; see "D256 amendment (D257)" below.)

## D256 amendment (D257)

Architect, 2026-12-08, **D257**. This supersedes D256's tolerance and D255's `need_down`. Everything else in
D255/D256 stands.

**1. Tolerance.** This adopts the coordinator's proposal.
- On frame 0, the presented part middle lies within one device pixel (`1/scale` logical px) of the exact aligned
  position, measured after ADR-0020's device-pixel snapping. At scale 1 the 0.75 px floor passes. At scale 0.75 the
  0.667 px miss passes.
- When the window-local offset is `L ≥ 2^22`, add D256's one-f32-step bound at `L`.
- The snapped result must be deterministic, so the cold check agrees exactly.
- Tests assert `|y − exact| < 1/scale` (plus `ulp_f32(L)` past 2^22), at scales 1, 0.75 and 2.

**2. `need_down` saturates `over` by construction.**
- **New definition:** `need_down = (limit − margin) − c_top − c_bot`, the layer's full available content height.
  This replaces the D255 definition, which measured from the trigger middle down.
  - Below this value, `over`'s output can still depend on `below`, and the min-height lift
    (`placement.rs:309-324`) is the case found.
  - Above it, nothing changes, because the layer can never be taller than `limit − margin`.
  - This is the engineer's "max(current need, min-height amount)", stated as one bound. It is still at most one
    window, so the cost remains O(viewport).
- **`need_up` is unchanged.** In the overflow branch `full − scroll = below + part_y`, which is independent of
  `above`.
- **The min-height clamp reads only the room.** `min(min_height, size.1)` uses `c_top + above + below + c_bot` from
  the saturated room instead of the natural `size.1`, so no estimate enters the decision.
- **Test:** the saturation property test runs over `over` with the min-height lift active (trigger at 270, limit at
  290, `min_height` 48), comparing below = `need_down` against below = `need_down` + x.

**3. The centre at y = 260 matches reka; keep it.**
- In reka's no-top-overflow branch, the wrapper is anchored at the bottom (`style.bottom = 0`). It gets
  `minHeight = min(item × 5, fullContentHeight)` and does not set `scrollTop`
  (`SelectItemAlignedPosition.vue:120-123, 146-162, 183`).
- A height below the minimum therefore grows the wrapper upward and lifts the item off the trigger, as ours does.
- This falls under the reference edge-clamp exception. The expected y is `over`'s `part_y`, not the trigger
  middle.

**4. Do not stop again on sub-pixel cases.** This replaces "stop and report" for that class.
- Implement D255 through D257 to completion.
- A difference smaller than one device pixel is a NIT under AGENTS.md "Measurement" unless it drifts, breaks
  determinism or flips an outcome. Record it in the report, or as a `guard.py issue` owned by P12, and continue.
- Stop only for a case where frame 0 is off by a device pixel or more inside 2^22, or where the pass or row bound
  fails.

## r1 engineering report

**Issue 681 remains open.** Three focused red tests exercise two conflicts
in the amended design. The seven ignored `list_anchor_` tests reproduced
plain and with `GUI_COLD_CHECK=1`.

- **D256's 0.5 px bound fails after the correct offset is written.**
  At scale 1 with a 4,193,000 px preceding row, frame 0 puts the part at
  y=139 for a trigger at y=138.25. The correct local offset is
  4,193,777.75 px, below 2²² and exactly representable. Layout applies
  4,193,777 px because ADR-0020 floors the offset to device pixels
  (`layout/place.rs:591`, `geometry.rs:491`). That adds 0.75 px after the
  coordinate write. The tall preceding row already supplies `Enough`.
- **At scale 0.75, even the nearest applied offset misses the bound.**
  With 24 px rows, frame 0 puts the part at y=138.66669 for a trigger at
  y=138. The layer is at the 10 px margin and the required offset is
  802 px. Adjacent whole-device-pixel offsets are about 801.333 and
  802.667 logical px. Both miss by about 0.667 px. More scan passes and
  exact local arithmetic cannot change that with the prescribed origin
  and ADR-0020's device-pixel placement.
- **D255's lower saturation threshold misses the minimum-height shift.**
  With the trigger at y=270, the limit at y=290, 18 px above the part and
  a 48 px minimum height, `over` lifts the layer from y=252 to y=242.
  The scan would use the same `Enough` result for 20 and 30 px of room
  below the part. The retained branch returns heights of 38 and 48 px
  respectively, even with the same scroll output. It also puts the
  centre at y=260 although the 16 px part fits whole at y=270
  (`placement.rs:309–324`).

The production implementation stopped at these counterexamples. The
counted scan, reserved passes, generator extension and 10k/1M work counts
are pending a decision on the saturated geometry and the presented-frame
tolerance. The original 1M repro remains red at y=−67. The 33,554,432 px
case still uses the inherited 0.5 px assertion and reports y=136 for a
trigger at y=139. No commit was made.

Reproduce the red cases with
`SHADCN_RS_AGENT=LIST-ALIGN cargo test -p gui --lib list_anchor_ -- --ignored --nocapture`
and again with `GUI_COLD_CHECK=1`.

The scoped `tools/check.sh` passed, including workspace compilation,
formatting, GUI Clippy, and the scoreboard ratchets.
