# PLOT-MARK-RADIUS r2, Codex verify (copied by the orchestrator)

PASS. F1 and F2 are FIXED. Both r1 repros pass, and every radius-only frame uploads 328 B.

| Finding | Repro | r1 upload | r2 upload |
|---|---|---:|---:|
| F1 | 8 → 4,096 rows, fixed 200 px viewport | 2,200 → 52,792 B | 328 → 328 B |
| F2 | 100 → 800 px viewport, fixed two samples | 1,280 → 6,880 B | 328 → 328 B |

- **F1:** a radius change no longer triggers the series loader (chart.rs:348).
  - The watcher still clones `c.rows` when it evaluates. So the result proves the upload cost is constant, not that
    the watcher does no work.
- **F2:** a matching M4 key reuses the columns and skips compute (m4.rs:477).

**Retained-key correctness.**
- **Checked by pixels:** replace, append, floor replacement and view change each match a fresh plot in the same
  frame (plot_marks.rs:1231).
- **Checked by reading the code:** drop. The runtime emits `Dropped` with its source slot (runtime.rs:1265), and
  `update_retained` rebuilds when that slot is the data or the floor (m4.rs:469).
- **Broken variant:** the engineer's broken-key run is recorded in the handoff at line 128.

```
test radius_upload_is_independent_of_columns ... ok
test radius_upload_is_independent_of_rows ... ok
test a_style_change_with_a_data_change_draws_the_new_data ... ok
```
