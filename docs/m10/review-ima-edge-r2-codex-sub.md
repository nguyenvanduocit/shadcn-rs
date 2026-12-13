# IMA-EDGE r2: verification of Codex's r1 findings (D456, a fresh Claude reviewer in the Codex slot)

**Verdict: PASS.** All three findings are FIXED. This was a verify-only round.

## Method

- The r1 setups were rebuilt in an independent file, `repro_ima_edge_codexslot.rs`, now deleted. It uses only the
  public engine API (`Node`, `Measure`, `trace_ask_on`, `question_pass`, `invalidate`, `trace_variant`,
  `cold_answer`) and shares nothing with the `typed_layout` harness.
- Each flex case asks h0 then h1 in one pass. The second answer and the child boxes are compared against a fresh tree
  asked h1, and that fresh tree is checked with `cold_answer`.
- Coverage: 4 schedules × fresh/warm × both orders, so 16 comparisons per test.
- Results: plain and `GUI_COLD_CHECK=1` each gave 6 passed, with 72 OK lines and 0 MISMATCH.
- The r1 tree no longer exists, so the ability to fail was shown by enabling the engine's broken forwarding variants.

## IMPORTANT 1, stretch turned an unrecorded limit into a known height: FIXED

`edge_stretch`, `edge_stretch_layout` and `edge_content` match fresh in all 16 comparisons:
- At h=16: 100×20, baseline 10, column 28×20, sibling at x=28.
- At h=68: 100×34, baseline 17, column 68×34, sibling at x=68.

With `SkipForwardValue`, 16 of 16 fail in each test, showing exactly the r1 numbers.

## IMPORTANT 2, a basis probe consumed the available height before keyword substitution: FIXED

`edge_keyword` matches in all 16 comparisons: widths 16 and 68, row 100×20, baseline 12.

The test fails under these variants:
- `SkipPropagation`: 16 of 16 fail.
- `DropKeywordForward`: 16 of 16 fail.
- `LastRunOnHit`: 8 of 16 fail, all of them warm, which is the hit path.

## IMPORTANT 3, grid auto-repeat counted an area-template row as a fixed track: FIXED

With areas, the measure gives `ans=Some(33.0) demands=[0]`. r1 gave 34 and asked child 1. This equals the placement
(33, boxes (0,30,40,10) and (40,30,40,5)) and the case without areas, on all four schedules.

There is no broken variant for this path.

## The engineer's regression tests

`typed_layout/forwarding.rs` reproduces the r1 trees, leaves and questions, with both orders, four schedules, and
fresh and warm runs. `forwarding::` passes 8 of 8 plain and 8 of 8 cold.

- `consume_limit`, `forwarded_height` and `last_reads.has` are gone from `layout/engine/`.
- The grid repeat count now comes from the row template only (`row_repetitions`, `grid.rs:1920`).

## Scope

Classes probed: 62, grid baseline contributors, and cold equality. No new class.
