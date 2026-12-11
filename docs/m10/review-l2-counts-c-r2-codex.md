# L2-COUNTS-C r2, Codex verify (copied by the orchestrator)

PASS. The no-wrap variant of F1 is FIXED. The original wrap repro still fails the one-layout bound, as #1031 records.

| Repro | Layouts of `[50% child, 60 px child]` |
|---|---|
| No-wrap row with a ratio | `[1, 1]` |
| The original wrap with a ratio, both baseline items on one line | `[2, 1]` (#1031) |
| The same wrap on its own, with the ratio removed | `[1, 1]` |
| A baseline row with no ratio under a flex column, as #1031 states it | `[2, 1]` |

**The early-stop boundary holds.**
- For a no-wrap row, `row_content` reads the items' hypothetical heights, which the baseline pass does not change
  (flex.rs:1760).
- For a wrap, `baselines_move_lines` uses the same participation test and per-line count as the baseline pass
  (flex.rs:1788). When it returns false, the pass skips every line.

All 144 box comparisons against `set_whole_ratio_runs(true)` passed on all four schedules, plain and with
`GUI_COLD_CHECK=1`. They covered no-wrap, wrap, wrap-reverse, shared and separate lines, and changes in baseline
participation. The repro file was deleted.
