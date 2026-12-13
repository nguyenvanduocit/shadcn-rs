# SELECT-OPEN-ALLOC r1: Claude review

**Verdict: PASS.** No IMPORTANT findings, one NIT with a repro that ran, nothing out of scope to file.

Departures from the brief:
- I built with `SHADCN_RS_AGENT=SELECT-OPEN-ALLOC`, the task's warm key (D348), instead of a reviewer key.
- The repro files were named `repro_select_open_alloc_claude.rs`. Both are deleted.

## The claim, reproduced (release, plain and `GUI_COLD_CHECK=1`)

| Case | frame_alloc | bindings | setups / unmounts |
|---|---:|---:|---:|
| Budget test, 1k / 10k | 1879 / 1878 | 9 | 0 / 0 |
| Aligned first open, row 0 | 1879 / 1877 | 9 | 0 / 0 |
| Aligned first open, rows 900 / 9000 | 1892 | 9 | 0 / 0 |
| Warm open / close | 1589 / 307 | 3 / 3 | 0 / 0 |

- **The budget is honest.** My repro measured the first-open frame and then four more frames with no input:
  1879 allocations, 9 bindings and the layer open, then 12, 1, 1, 1 allocations with 0 bindings.
- **Cold check.** The debug run with `GUI_COLD_CHECK=1` showed no mismatch (37,982 at 10k).
- `a_cut_never_falls_inside_a_grapheme_a_style_run_splits` passed plain and cold.

## NIT 1 (class 11): the new generator case cannot detect the stale-scratch bugs

**Code path.** `crates/gui/src/text/tests/cluster.rs:370-374` sets the RTL run family to
`["Unlisted test face", SANS]` over a paragraph in `FontFamily::INTER`, which is `["gui Inter"]`. Three different
scratch states all resolve to `gui Inter` first:
- a family buffer that was not cleared (`text/mod.rs:713-716`);
- a paragraph and run mixed up;
- the correct stack.

So the referee sees identical shaping in every case.

**Repro.** Widths None, 60 and 30, per run family:

```
REPRO correct     [(1125106688, 1103626240), (1112363008, 1120272384), (1105444864, 1125449728)]
REPRO not_cleared [(1125106688, 1103626240), (1112363008, 1120272384), (1105444864, 1125449728)]
REPRO mixed_up    [(1125106688, 1103626240), (1112363008, 1120272384), (1105444864, 1125449728)]
REPRO mono        [(1126680576, 1103626240), (1114636288, 1120272384), (1108344832, 1125449728)]
```

**Fix.** Give the run a first face that resolves differently, for example `FontFamily::GEIST_MONO`. Then show that
the broken variant (drop `stack.clear()`) goes red. The production code itself is correct: Parley 0.13 resolves
properties inside `push` and `push_default` (`builder.rs:55-71`).

## Probed, no finding

- **Kept displays** (`paint.rs:3527-3544`, `3602-3606`):
  - Reuse requires `recorded == 0`, empty old items and an equal site, so the kept display equals a fresh one in
    everything except `generation`.
  - `ptr_eq` keeps a display from being retired while it is still shown.
  - The cold check compares items.
- **Rare fallback.** When `Arc::get_mut` fails, the code now builds `Display::new(take(scratch))`. The old code lost
  the items in this case.
- **Scratch lifetime.**
  - `family_names` is bounded by the longest stack plus one.
  - The painter's recording scratch keeps its trim.
  - No user code runs inside shape or record.
- **Library rules.** No new unwrap, expect or indexing, and no silent change to a value.
- **Measure counts.** Unchanged in the filtered slice harness.
- **Failure classes probed:** 1, 2, 11 (NIT 1), 12, 13, 28, 45.
