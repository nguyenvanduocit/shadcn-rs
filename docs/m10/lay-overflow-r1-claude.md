# LAY-OVERFLOW r1: Claude review (reviewer subagent, 2026-11-30)

**PASS.** No IMPORTANT findings.

## Plausible

None.

There is one branch the check test did not reach. In `relayout` (`engine/mod.rs`), when the parent has no placed final layout (`!cache.has_layout()`), the union is updated but `layout.scrollable_overflow_rect` is not. ADR rule 6 says this case always lays out anyway.

## NITs

- The report cites the wrong issue number for single-box re-placement. It is the LAY-DIRTY "Single-box OOF re-placement" row.
- The `positioned_size_change` issue (filed by POPFIX against LAY-OVERFLOW) is still open, but the test now passes. Close it.
- `block.rs` (align-content): overflow is now recomputed only for final layouts, not for size probes. This is harmless, because nothing reads a probe's overflow.
- Claim 3 understates the cost. A change on a positioned box sets `reposition`, which goes all the way to the root. This was already true before the change, and LAY-DIRTY owns it.

## Checked

| Area | Result |
|---|---|
| Budgets (release `overflow_measure`) | Constant at n = 100, 1,000 and 10,000: in-box rename 4/2, escaping shrink 4/2 with walk 1, equal-width 2/1. |
| D129 | Hoisted shrink: 4 calls, 2 misses, 2 walks. |
| POSITIONED-RESIZE | A diagnostic only. |
| Referee | Independent: `model_overflow` and `positioned_model` are on the test side. |
| Plain and cold runs | `typed_layout` 63 passed; `--lib layout` 170 passed, 1 ignored. |
| Per-axis clip | Matches CSS Overflow 3 §3.1. |

## Check test

The check test (`qa_overflow_claude.rs`, now deleted) compared every box and `scrollable_overflow_rect` against a cold build, plain and cold, on all four schedules.

Layouts covered:
- scroll flex
- grid (LTR and RTL)
- block (LTR and RTL)
- RTL flex and typed columns
- absolute columns in bordered, padded RTL and grid containing blocks
- clip on x only
- nested fixed columns
- absolute-in-absolute
- `position: fixed`

Edits:
- scripted: shrink, grow, tie, extreme
- seeded: 30 × 12 steps, with multi-edit passes

Both tests passed.

## Classes probed

1, 4, 7, 9, 11, 13, 16, 18.
