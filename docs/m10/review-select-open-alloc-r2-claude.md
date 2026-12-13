# SELECT-OPEN-ALLOC r2: Claude verify-only

**Verdict: PASS.** All three points are FIXED. No new findings and nothing out of scope.

## 1. NIT 1 (the generator could not see stale family scratch): FIXED

- `cluster.rs:326-341` adds a seeded `"iiiW"` probe that swaps Inter and Geist Mono between the paragraph and the run.
  It compares against the same face shaped alone in a fresh text system.
- The RTL run is now `GEIST_MONO.names(["Unlisted test face", MONO])` over Inter (`cluster.rs:388-390`).
- In the repro, both stale variants change the advance, plain and cold:

  ```
  probe inter/mono correct 1122396160 stale 1117968384 mixed 1117968384
  probe mono/inter correct 1117968384 stale 1122396160 mixed 1122396160
  rtl correct 1122996224 stale 1121970176 mixed 1121400832
  ```

- The clear goes through `Scratch::reuse()` (`text/mod.rs:3927`).

## 2a. Picture panic (Codex r1 IMPORTANT 1): FIXED, and the fix is sound

- `paint.rs:3493-3504` swaps the retained input for `Input::Recording` before drawing. The input and the display are
  installed together only after the draw returns (`3561-3590`).
- After an unwind, the entry still holds `Recording`. The unchanged-chunk early return matches only `Input::Node`
  (`3410`), so the retry records the chunk again.
- An abandoned `Recording` entry is dropped by the existing eviction of unseen entries (`1844`), and its pieces are
  unpinned.
- `self.target.take()` (`1306`) is restored only on success. A retry after a panic takes the full `record_ordered`
  rebuild.
- `recovered_picture_frame_shows_black_at_center` and `retry_after_picture_panic_matches_fresh_recording` pass, plain
  and cold.

## 2b. family_names (Codex r1 IMPORTANT 2): FIXED

- `family_names` is now a `Scratch`. It is trimmed in `end_frame` (`text/mod.rs:3081`) by the same peak-and-age rule
  the other draw buffers use (`3940-3957`).
- `font_family_heap`, plain and cold: after 64 ordinary frames, live bytes for 1, 2,048, 32,768 and then 1 names were
  `[589854, 589758, 589758, 589854]`. In r1 the 32,768-name pulse left 2,163,857 B.

## r2 contract tests: all pass, plain and `GUI_COLD_CHECK=1`

| Case | frame_alloc | bindings | setups / unmounts |
|---|---:|---:|---:|
| Budget test, 1k / 10k | 1879 / 1878 | 9 | 0 / 0 |
| Aligned first open, row 0, 1k / 10k | 1879 / 1877 | 9 | 0 / 0 |
| Deep first open, rows 900 / 9000 | 1892 | 9 | 0 / 0 |

These match r1, so the r2 fixes cost no allocations. The API-snapshot drift is IMA-EDGE's (#1152).
