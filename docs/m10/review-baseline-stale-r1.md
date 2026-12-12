# BASELINE-STALE r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** BASELINE-STALE, issue 1033 (systemic).
- Canonical: the brief and the "Round 1 (engineer)" section of `docs/m10/baseline-stale-handoff.md`; ADR-0014 and
  ADR-0027 as amended; `docs/research-2026-12-12-baseline-cache.md`.

**Scope** (uncommitted diff of these paths):
- `crates/gui/src/layout/engine/cache.rs`
- `crates/gui/src/layout/engine/mod.rs`
- `crates/gui/tests/typed_layout.rs`
- the two ADRs
- the research note

## What changed
**The bug.**
- A relayout boundary is a node whose parent fixed its size and asked nothing else. It was laid out alone after a
  style edit below it, and the change stopped there.
- But the parent also reads the node's first baseline. On the failing seeds the boundary's baseline moved while its
  size stayed the same, so the parent's answer kept the old baseline: live differed from cold.
- A non-boundary node is checked by `verify`, which compares the whole output. Only the boundary path skipped that
  comparison (failure class 26).

**The fix.**
- `cache::answers_as_before` is now the one comparison, used by both `verify` and the boundary path. It compares
  every `LayoutOutput` field by name, except scrollable overflow, which reaches the parent through the overflow union.
- `NodeCache::final_answer(input)` returns the final layout the parent used. It survives the cache clear and is
  found only for the question it answered.
- A boundary laid out alone compares its new answer with that one. When they differ, the change goes up the way a
  failed check does.
- Broken variant: `set_boundary_size_only`, test-only.

**Generator and gates.**
- `generator_steps` is removed. Baseline-row seeds take edits, and pass on 300 + 150 + 75 seeds on four schedules.
- `layout_bench` counts are identical, LAYOUT-MEASURE is identical, and the bridge scaling test passes.

## Hunt for
1. **Is the boundary comparison complete?**
   - Is every field the parent reads in the compare? That covers the first baseline in both axes, size, content
     size, margins and collapse flags (block margin collapse through a boundary), and `top_margin` / `bottom_margin`
     sets.
   - Is leaving out scrollable overflow sound? Find a parent that reads a child's overflow other than through the
     union.
   - Could Taffy fields be compared by value where the parent reads only part of them, causing needless propagation?
2. **Is `final_answer` correct?**
   - Can it be missing when needed: a first layout, a cache clear, an earlier measure-only question, or a boundary
     whose parent asked a different question since (stale question)? What happens then: propagate, or silently
     skip?
   - Can it be stale: the parent re-asked at another size, then the boundary was edited?
3. **Does the propagation reach the right place?**
   - When the answer differs, does the change reach the parent and everything that aligns on it: a baseline row two
     levels up, grid baseline alignment, inline/text baseline, or a typed `row` with baseline?
   - Is it on all four schedules, including batched parallel (BATCH_NODES)?
4. **Does no-regress hold?** An edit that moves no baseline must cost the same as before. Do any common shadcn
   shapes now propagate more? If you can, compare `layout_measure_count` / `overflow_measure` counts.
5. **Generator and referee.** Is the cold referee independent (class 11)? Is the broken variant test-only, with no
   runtime cost?

## Rules
- Read-only. Repro tests only in your own file (Codex `crates/gui/tests/poc_bs_codex.rs`, Claude
  `crates/gui/tests/repro_bs_claude.rs`), deleted after.
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=BASELINE-STALE`. Filtered tests only.
- An IMPORTANT finding needs a code path and a repro that was run; without a run repro it is PLAUSIBLE.
- Another engineer (FIELD-QUALIFIED-NAMES, component/profile/telemetry files) edits at the same time; ignore those
  files.
- Verdict: PASS or FAIL, with findings.
