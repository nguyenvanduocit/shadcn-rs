# D334 (gpui research follow-ups): status and handover, 2026-12-11 ~01:20

**RESUMED ~01:35, sequential (the owner: "tuần tự làm từng task một").**
- **PLOT-HOVER-SCALE:** fmt applied; 15/15 tests pass plain and cold; check.sh is clean on its paths (the only failures belong to other tasks). r2 verify is running: Codex 28e35f44 reruns C1 and C2, Claude reruns I1.
- **DRAW-BATCH-COUNT:** **done**, d90aa99f (gate PASS; r2 verify PASS by Codex and Claude).
  - Every count is taken where the call is issued; canvas_* fields keep comparisons in one scope; floor and reached bracket the optimum.
  - 11 pages measured; the most reordering could gain is runs/floor 3.0x on `mixed`, and every shadcn page is at its floor.
  - Whether to build reordering is the owner's call.
- **HIT-TABLE-MEASURE:** r1 code done; r1 review running (Codex 334a5250, Claude); brief docs/m10/review-hit-table-measure-r1.md.
  - HIT-MEASURE harness: compositor scroll and signal-driven transform frames are 0/0.
  - Filed for T3: issue 956 (a running zoom animation walks the table every tick) and issue 957 (the windowed list's UI scroll frame walks and rebuilds every time).
  - Issue 936 fixed (red → green, generator check added). check.sh exit 0.

The "D334 supervisor" heartbeat is gone. No loop drives this work any more; whoever resumes drives it.

## Rules for whoever resumes

- **D340: one engineer writes source at a time, never in parallel.** Reviewers stay read-only and may run alongside the writer. They put repros only in their own `crates/<crate>/tests/poc_*.rs` files (a Claude reviewer may name its file `repro_*`).
- **D336: only the merger commits** (paseo 0292b95e), through `python3 .claude/guard/guard.py merge <TASK> --msg ... <paths>`.
  - The merger's gate compiles the live tree. Before you ask it to gate, gui must compile and no engineer may be mid-edit. Pause the writer, wait for `cargo check -p gui --lib --tests` to stay green, ping the merger, then resume the writer when it answers.
  - If the merger hits a Claude limit, reload it (`paseo agent reload`) and resend.
- **Engine-lane review:**
  - Round 1: Codex and Claude hunt, independently.
  - Round 2 and later: the kept reviewer reruns its own repros only.
  - Briefs and findings live in `docs/m10/review-<task>-r1*.md`.
- **Codex reviewers in paseo:** create them with `settings.modeId: "full-access"`, provider `codex/gpt-6.2-astra`, thinking high.

## Done (8 of 10)

| task | commit |
|---|---|
| TIMER-SPAN | 314d0ef2 |
| SLEEP-EPOCH | a9fdb1e8 |
| INSTR-THREAD | 54bbe305 |
| CANVAS-TOPMOST | 8916f434 |
| HIT-INDEX-GEN | 65e783a0 |
| LAYOUT-MEASURE-COUNT | c2915cf6 |
| TEXT-CUT-CLUSTER | e4881084 |
| TIMER-SPAN-REDRAW | e9a64200 |

## Open, in this order

### 1. PLOT-HOVER-SCALE: **done**, a856a905 (r2 verify PASS by Codex and Claude; issues 945 and 920 fixed, 931 closed). The notes below are history.

The fix decisions D1-D4, N2 and N3 are all in, and gui compiles. 15 task tests pass plain and cold. The three r1 repros (C1, C2, I1) are permanent tests, red before the fix and green after. The 400-case referee catches both broken variants. Class 44 is added.

Left to do:
1. Apply 6 rustfmt wraps (plot.rs ~1323/1347/1354/1381, series.rs ~721/1200).
2. Rerun the 15 tests plain and cold; one test-only cast changed after the last run.
3. Rerun the scoped check.sh.
4. r2 verify (Codex 28e35f44 reruns C1 and C2; a verifier runs Claude's I1).
5. Merge.

Details are in the handoff's "r2 state" section.

- **Claimed paths:** crates/gui/src/chunk/plot.rs, chunk/series.rs, interact.rs, canvas/ (tests), docs/failure-classes.md.
- **Canonical decisions:** docs/m10/review-plot-hover-scale-r1-findings.md (D1-D4, N2, N3).
  - Both r1 reviewers found that the pointer x is rounded to the data grid before the distance test.
  - Codex also found that y is reversed in the series walk when a plot is rotated inside a stretched parent.
- **State:** docs/m10/plot-hover-scale-handoff.md, "r2 state" section (written by the stopped engineer). The full Codex repros are in docs/m10/review-plot-hover-scale-r1-codex.md.
- **Next:**
  1. Finish r2.
  2. r2 verify by Codex 28e35f44: it reruns C1 and C2. Also send the Claude I1 repro (in the findings) to a verifier.
  3. Merge.
- **Issues:** 920 fixed and 931 closed (not a bug). 945 stays open until r2 passes. Also filed: 953 (stale `events.rs` doc, owner input) and the long-term issue on the walk bounds (owner performance-dx-lead).

### 2. DRAW-BATCH-COUNT: r2 not started (ledger round 1 of 3; the next launch is r2)

- **Claimed paths:** crates/gui/src/gpu/batch.rs, gpu/frame.rs, gpu/mod.rs, scene.rs, crates/shadcn/tests/draw_batch_measure.rs, tools/measures.txt. Also docs/failure-classes.md, crates/gui/src/chunk/runtime.rs (replay tally) and docs/api/gui.txt at merge.
- **Canonical decisions:** docs/m10/review-draw-batch-count-r1-findings.md.
  - D1: count where the GPU call is issued (data replay, mask passes).
  - D2: compare only counts over the same scope.
  - D3: report `batch_floor` (a true lower bound) and `batch_reached`, and have the referee check floor <= optimum <= reached.
  - D4: measure on realistic verdict pages.
  - D5: class 45.
- **State:** docs/m10/draw-batch-count-handoff.md (r1). The tree holds the r1 code. Its only gate failure is the public API snapshot: regenerate it with `python3 tools/public_api.py --write`, and mark the `batch_*` fields `#[doc(hidden)]`.
- **Owner question still open:** cut D4 to the reviewers' two pages, `apart` and `mixed`, and do one Codex-only verify? The orchestrator recommended yes; the owner has not answered yet.

### 3. HIT-TABLE-MEASURE: not started (planned)

- **Spec:** docs/research-2026-12-10-gpui-bounds-tree.md, T2 (~line 282). Add a `HIT-MEASURE` harness to tools/measures.txt, measure only.
- It shares tools/measures.txt with DRAW-BATCH-COUNT, so start it after that task merges.
- **Owner question still open:** park it? It is measure-only and fixes nothing. The orchestrator offered this; the owner has not answered.

## Uncommitted files in the tree that belong to these tasks

- **PLOT-HOVER-SCALE:** crates/gui/src/chunk/plot.rs, chunk/series.rs, interact.rs, canvas/tests.rs. Plus docs/m10/plot-hover-scale-handoff.md and review-plot-hover-scale-r1*.md.
- **DRAW-BATCH-COUNT:** crates/gui/src/gpu/batch.rs (new), gpu/frame.rs, gpu/mod.rs, scene.rs, crates/shadcn/tests/draw_batch_measure.rs (new), tools/measures.txt. Plus docs/m10/draw-batch-count-handoff.md and review-draw-batch-count-r1*.md.
- **Process notes:** AGENTS.md (D340 one-writer rule), docs/decisions.tsv (D340), docs/issues.tsv, this note.

## Research notes

- docs/research-2026-12-10-gpui-{hang-journal,bounds-tree,layout-cache-truncation}.md
- docs/m10/research-gpui-hang-peers.md
