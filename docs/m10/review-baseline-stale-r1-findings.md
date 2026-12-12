# BASELINE-STALE r1, merged findings (r2 brief)

Reviews: Codex FAIL, 2 IMPORTANT work-count regressions, both reproduced (`review-baseline-stale-r1-codex.md`).
Claude PASS, with a long-term NIT on the same root (`review-baseline-stale-r1-claude.md`). Round 2 of cap 3. In r2 the
kept reviewers verify only.

The correctness fix holds: live == cold on all four schedules, including batched, and the generator seeds take
edits. What fails is the cost. The boundary now propagates when the parent read nothing that changed.

## F1 [IMPORTANT]: `final_answer` misses after a resize
- **Code path:**
  1. The parent records its latest question in `c.input` (mod.rs:2720), then takes a cache hit for an equivalent
     question (cache.rs:1195). The kept entry has its original `LayoutInput`.
  2. `final_answer`'s exact-input lookup (cache.rs:1076) misses.
  3. `relayout` treats the miss as a change (mod.rs:2151).
- **Effect:** resizing 400→500, then editing a fixed child to the same measurement, costs `(2,1)` → `(1002,2)` over
  1,000 siblings.
- **Fix:** find the answer by the same equivalence the cache hit uses, the one judgement of "same question"
  (class 26), not by exact input. Or record the answer the parent actually used when it was used. The fallback for
  a truly missing answer stays conservative.

## F2 [IMPORTANT]: a change only the parent does not read still propagates
- **Code path:**
  - `answers_as_before` compares the whole `Baselines` (cache.rs:328), but a typed row reads only `.first`
    (typed.rs:756).
  - Changing only `last` (real text measurement produces it, leaf.rs:457) costs `(2,1)` → `(1003,2)`.
- **Same root as Claude's NIT:** a flex column reads only its first item's baseline. So a middle row's baseline move
  reruns the whole list: n 1000 costs 1023 calls vs 19.
- **Fix, at the owner:** compare what the parent read, not the whole answer.
  - Record per child what the parent read of its answer when it last laid it out: first baseline, last baseline,
    neither. This is the way `parent_use` already records a fixed size.
  - The boundary propagates only if a read part changed. `verify`'s full comparison stays as it is where the whole
    answer is the question.
  - Prior art: Flutter's `_parentUsesSize` / baseline-read tracking (cited in the research note) does this more
    coarsely. Record what you adopt in the research note.

## Tests (red first: both Codex repros, `bs_comparison` and `bs_last`)
- Add the resize and last-only cases.
- Add Claude's middle-row list (n 100 and 1000) as a cost test that must equal the old rule when no read part
  changes.
- The generator stays green on four schedules, plain and cold.
- A broken variant (whole-answer compare) is caught by the cost tests.
- Gates as in r1: layout_bench, LAYOUT-MEASURE, and the bridge scaling test.

## Not in this round
The third "same answer" judgement in profile attribution (`run()` ~2385) is out of scope. Either file it, or align
it if it falls out of the same helper for free.
