# STEADY-LIST-HOOK r1: Codex review (paseo 7e73811e)

**Verdict: FAIL**

## IMPORTANT: a clamped scroll request leaves `ListState::anchor()` on the wrong row

**Code path (virtual_list.rs):**
1. While a request is pending, the layout pass skips anchor reconciliation.
2. The pass then clears the request (:3054).
3. It certifies that same pass as settled (:3093).
4. Later steady frames reuse the cached result (:2850, early return), so the reconciliation that would recover the
   visible row and its key never runs.

**Repro `resting_clamped_anchor`:**
- 100 rows of 20 px in a 200 px viewport.
- Scroll to row 99, settle, then request row 98 and run another steady frame.
- Both requests clamp to a viewport top of 1,800 px, which is exactly row 90.
- An inert `on_layout` callback forces a fresh measurement at the same position, for comparison.

**Result:**

| Source | Row | Key | Offset |
|---|---|---|---|
| Cached anchor | 98 | none | 0 |
| Fresh measurement | 90 | 90 | 0 |

- The assertion fails both plain and with `GUI_COLD_CHECK=1`.
- The repro file is deleted.

## What held
- The three new measure baselines match the exact scoreboard gates for setups, unmounts and bindings
  (`tools/score.py:89`).
- Both message-scroller overruns predate this patch: script p95 22.003–25.003 ms and peak commit allocations 660,
  over three runs (`docs/m10/list-bench-recheck.md:13`).
