# RATIO r2 brief (engine lane, round 2 of 3)

r1 failed on both reviews:
- `docs/m10/review-ratio-r1-codex.md`: 5 IMPORTANT findings.
- `docs/m10/review-ratio-r1-claude.md`: 2 IMPORTANT findings, plus issues #1119 and #1120.

The architect then refined the contract. The canonical brief for this round is **§9.1** of
`docs/research-2026-12-12-layout-bridge-root.md`, together with D433 (rules L1–L7) and D434 (enforcement and the Taffy
paths). Implement §9.1 as written. In short:

- **L1–L3, limits.**
  - Limits transfer only from block to inline.
  - The block axis takes only its own min and max.
  - A transferred inline limit clamps only an auto width that is not an explicit stretch. In flex every stretch is
    explicit, `normal` included.
  - A flex item's main size ignores transferred limits.
  - Any minimum beats a transferred maximum.
  - This fixes all six cases in Codex finding 1 and #1108. `column` becomes 400x20, and #1119 matches Chrome's 100x20
    with no better.tsv row.
- **L4–L5, inline size from content.**
  - The ratio applies once the inline size is known from any source, content included.
  - Inline transfers from block only for a definite height with an auto width.
  - `leaf.rs` calls the shared rule instead of keeping its own copy. This fixes Claude finding 1.
- **L6–L7, percentages and the percentage basis.**
  - Limits resolve against `LayoutInput::parent_size` inside `ratio.rs`. Adapters never transfer.
  - Children's percentage basis is the ratio height before content. Only a size the parent imposes may replace it,
    never a measured size.
  - This fixes Codex findings 2 and 3 and Claude finding 2.
- **Taffy paths.**
  - The root adapter covers every display, with the viewport width as an implicit stretch (Codex finding 4).
  - The absolute-box adapter is built with the caller's containing block and passes only resolved block-to-inline
    limits.
  - General-grid items keep showing Taffy the ratio, as before RATIO.
  - The remaining wrong grid rows go to #1121, now owned by GRID-RATIO. Keep them as one named ignored test, not as a
    waiver in the matrix.
- **Enforcement by type (Codex finding 5, #1120).**
  - Engine algorithms see `aspect_ratio()` as `None`.
  - The real ratio is an opaque `Ratio` with a private scalar. Natural image ratios go through `Ratio::natural`.
  - Add a `compile_fail` doctest proving the scalar cannot be read.
  - The scan shrinks to one token rule: `aspect_ratio` under `layout/` outside `ratio.rs` and the general-grid adapter.
- **Matrix.**
  - Chrome goldens cover every pair across seven factors: context, inline-size source, own limits, content, box kind,
    box-sizing and scroll container. Seed it with Codex's 1,104 combinations.
  - It must catch four broken variants (§9.1).
  - The layout generator gets ratio edits, including `min-height:0` and percentage limits (Claude's NIT).

Every reviewer repro becomes a permanent test, shown red then green, plain and cold.

The closure inventory in `crates/gui/tests/process_state.rs` needs RATIO's `LayoutRun` row. ON-LAYOUT-REMOVE updates the
other rows. Claim the file only after ON-LAYOUT-REMOVE merges, or ask the orchestrator.

Keep:
- the existing Chrome goldens and the 6,688 Taffy fixtures, except rows §9.1 names;
- layout_bench 5000 at 170,007 misses and 60,000 leaf measures;
- the scoped check.sh.

Resolve 1102, 1103, 1104, 1108, 1119 and 1120. Add an "r2" section to `docs/m10/ratio-handoff.md`.
