# LAY-OVERFLOW r2: fix brief (orchestrator, 2026-11-30)

Round 1 reviews:
- Codex: FAIL, one IMPORTANT finding (`docs/m10/lay-overflow-r1-codex.md`).
- Claude: PASS with NITs (`docs/m10/lay-overflow-r1-claude.md`).

This is engine lane, cap 3, round 2. Fix the finding at its root and verify. Do not widen the scope.

## 1. Positioned candidates the root owns cost one lookup each (Codex IMPORTANT, class 13)

The workload:
- static (non-positioned) rows;
- each row has an 8×8 absolute icon and a label;
- the root is static, so the initial containing block owns every icon.

Widening one in-box label costs N + 2 calls: 102, 1,002 and 10,002. That is one miss and zero placements; geometry is correct.

Code path:
1. `engine/mod.rs:1186` calls Taffy's root layout.
2. Taffy 0.15.1 `src/compute/mod.rs:165` runs the initial-containing-block pass even on a cached root answer.
3. Its loop at `oof.rs:778` lays out every still-unclaimed candidate.
4. Each of those is a counted cache hit at `engine/mod.rs:1836`.

The positioned index (`mod.rs:1622`) covers only candidates a container claims during its own algorithm.

The rule comes from D129 and ADR-0042: every containing block, including the initial one, goes through the positioned index. A candidate whose contribution and static position did not change is not visited. A cached root answer must not re-run the ICB loop over unchanged candidates.

Choose the mechanism:
- the engine owns the ICB pass, the same way it owns other containing blocks;
- or it skips Taffy's root OOF pass when the root's index has no dirty candidate.

Name the mechanism in the report. Peer reference: Blink `LayoutBlock::LayoutPositionedObjects` with `PositionedLayoutType` and the `NeedsPositionedMovementLayout` bits. Search with `refx`.

Tests, red first, plain and with `GUI_COLD_CHECK=1`:
- Codex's `static_rows_with_absolute_icons`, made permanent in `typed_layout.rs` or `overflow_measure.rs`. Assert the D128 in-box budget (≤ 4 calls, ≤ 2 misses) at n = 100, 1,000 and 10,000, and cold equality of every box.
- A variant where the edited row's icon really changes, either through its static position or its size. It must still match cold.
- `position: fixed` claimed by the root.
- An ICB case in the seeded positioned generator: static root, candidates owned by the root. Add the `overflow_measure` harness case so `score.py --measure` tracks it.

## 2. NITs

- Fix the issue number the report cites for single-box re-placement. It is the LAY-DIRTY "Single-box OOF re-placement" row.
- Close the open issue "release overflow_measure positioned_size_change fails…" (filed by POPFIX against LAY-OVERFLOW) with `guard.py resolve N fixed`. It passes now.
- Claude's unreached branch: in `relayout`, `!cache.has_layout()` updates the union but not `scrollable_overflow_rect`. Either show with a test that ADR rule 6 always lays out in that case, or patch it.

## Rules

- Claim: unchanged (`layout/engine`, `typed_layout.rs`, `overflow_measure.rs`, reports).
- POPFIX is in round 2 on `layout/write.rs`, `layers.rs`, `access.rs` and `binding.rs`. Do not touch those files.
- Run only what you touched, plain and cold: `typed_layout`, `--lib layout`, release `overflow_measure`. Then run `python3 tools/score.py --measure`.
- Do not commit. Add a "Round 2" section to `docs/m10/lay-overflow-r1-report.md` and reply in a few lines.
