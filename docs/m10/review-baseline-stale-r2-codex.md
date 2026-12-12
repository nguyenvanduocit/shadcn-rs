# BASELINE-STALE r2, Codex verify (copied by the orchestrator)

PASS. F1 and F2 are FIXED. Both repros are back to 2 calls and 1 miss over 1,000 siblings, and switching the r1 rule
back on reproduces both regressions.

| Repro | Before 1033 | r1 | r2 |
|---|---:|---:|---:|
| `bs_comparison`: a resize, then an edit with the same measurement | (2, 1) | (1002, 2) | (2, 1) |
| `bs_last`: only the last baseline changes | (2, 1) | (1003, 2) | (2, 1) |

**No new baseline regression found.**
- On four schedules, 264 incremental edits matched fresh sequential builds on geometry and overflow.
- Cases: `align-self: baseline`, wrap, reverse directions, a hidden or absolute first child, and typed rows whose
  first baseline appeared, disappeared or moved to another child.
- The aligned sibling moved in 136 comparisons; the runs covered 940 boundary edits and 100 parallel jobs.
- Another 36 comparisons switched grid alignment between stretch and baseline, crossing between the fast path and
  the fallback. All matched cold.
- `run_own` resets the read set on a final layout (mod.rs:2492), and size-only runs return before the algorithms
  narrow it.

**Side note, pre-existing.** A `display: none` grid child had `Layout.order` 5 live and 0 cold under both the r2 rule
and the r1 rule. The geometry comparison left that hidden field out. The orchestrator filed it as an issue.
