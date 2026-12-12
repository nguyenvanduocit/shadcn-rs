# IMA-INTRINSIC r1 review brief (engine lane, cap 3; r1 hunts, later rounds verify only)

## Canonical design
- ADR-0055 §1, "Three questions" (D416), and §4, "Who answers what".
- D416–D421.
- `docs/research-2026-12-12-layout-bridge-root.md`.

What the design requires:
- Each node answers the intrinsic min/max-content pair as a separate query. The query is width-only and cached.
- Each context has a defined answerer:
  - block and flex: Blink's `ComputeMinMaxSizes`;
  - a row: the sum of its items' contributions;
  - a single-line column: the largest item;
  - column-wrap: the declared exception.
- A width-alone question never runs preliminary layout.
- `automatic_minimum` is a measure-side rule, owned by `ratio.rs`.
- Issues 1111, 1112 and 1125.

The engineer's evidence is in `docs/m10/ima-intrinsic-handoff.md`; the merge paths and contract-tests line are at its
end. Release `layout_bench` misses went from 170,007 to 145,006.

## Rules
- Read-only.
- Repro tests go only in your own `crates/gui/tests/poc_<tag>.rs`. Delete them when you are done.
- No git writes, no /tmp, no full suites. Run filtered tests only, with `SHADCN_RS_AGENT=IMA-INTRINSIC`.
- An IMPORTANT finding needs a code path plus a repro you ran, plain and with `GUI_COLD_CHECK=1`. Without a run repro
  it is PLAUSIBLE.
- Sub-visible numeric differences are NIT.
- HANDLE-WORKLIST may be editing list and scroll files at the same time. Ignore them.

## Hunt for
1. **Chrome and Taffy correctness of intrinsic sizes in every context.** Cover block with floats or inline content,
   flex row and column, wrap, column-wrap, grid tracks with auto/min-content/max-content/fit-content, typed row, column
   and stack, absolute, the root, text with long words and white-space, percentages and calc in intrinsic
   contributions, padding and border, min/max clamps, and ratio boxes (`ratio.rs`). Find any cell where min/max-content
   differs from Chrome 145 or from the previous engine where it matched Chrome.
2. **Width-only soundness.** Look for any intrinsic answer that depends on a height, an available block size or a
   percentage block basis, yet is cached width-only. A stale intrinsic answer is a cold mismatch, so look for one.
3. **No preliminary layout.** Look for any path where an intrinsic question still runs layout or measure (class 35/57
   on the trace).
4. **Bounded by construction.** Use the R2 structural bound and the R5 slope over depth and siblings. Check that
   #1111 and #1112 are really fixed by the design and not by a loosened bound. The 32 remaining non-intrinsic overruns
   are filed to IMA-KEYS (#1126, #1127); check that they are honestly non-intrinsic.
5. **Referee independence.** Both broken variants must really fail. The referees must use their own question identity
   (class 35).
6. **Cost.** Misses fell to 145,006. Check that this is not a lost cache invalidation: every step must still equal a
   cold rebuild. Check that a steady frame does no new allocation.

## Verdict
PASS or FAIL. Classify findings as IMPORTANT, NIT or file-as-issue, with file:line and the repro command.
