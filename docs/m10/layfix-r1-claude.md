# LAYFIX r1: Claude review (reviewer subagent, 2026-11-30)

**PASS.** No IMPORTANT findings.

The root cause is the real state transition. `invalidate` reset every child's `tight` flag but kept its stale loose `input`. The fix sets children to `ParentUse::Unasked` instead, and makes a child `FixedOnly` only in the same `record(true)` call that sets the input. That is Flutter's rule (`object.dart:2870/2890`): the boundary flag and its constraints are always set together.

Pruning is unchanged:
- `score.py --measure`: 8 cases, 0 regress.
- A steady frame makes 0 calls.
- A same-width rename makes 2 calls.

Test runs, all passing plain and cold:
- The K6 repro.
- `typed_layout`: 54 tests, including the generator over 300 seeds × 24 steps × 4 schedules.
- 600 more generator seeds.
- `typed_elements`: 14 tests.
- `layout::engine`: 19 tests.

NITs:
1. The generator's new step 8 is not shown red on the old code. It was traced by hand only.
2. The `parent_use` field lost the old field's doc comment.

Filed to M12, pre-existing: when a boundary's scrollable-overflow rect moves, the parent runs over every child. A width-changing rename in 1,000 rows makes 1,005 calls.
