# LIST-ALLOC-SLUG r1 review brief

**Lane and round.** Engine lane, cap 3. Codex and Claude review independently. Round 1 hunts.

**Inputs.**
- Handoff: `docs/m10/list-alloc-slug-handoff.md` (merge paths, evidence).
- Research note: `docs/research-2026-12-13-list-alloc-slug.md`.
- Issues:
  - #1117 (list-heights part). The rest of the regression is #1134, owned by PERF-DX. Do not hold that remainder against this task.
  - #1075.

## What changed

1. **#1117.** A published `Heights` snapshot no longer forces a sum-tree path copy on the next height edit. Before the fix, 10 edits on a 10k-row list cost 87 allocations; now they cost 0. The change is in `list/extent_tree.rs`, `virtual_list.rs` and `virtual_list/outputs.rs`.
2. **#1075.** Slug glyph blobs expire one second after last use on the presentation clock. Before, they expired after "a few frames" (failure class 46). Idle renderers ask the compositor for the earliest Slug or spare-layer deadline. Expiry frees glyph ranges and releases an empty grown buffer. The change is in `gpu/slug.rs`, `gpu/frame.rs` and `gpu/mod.rs`.

## Hunt

1. **Published-output contract (ADR-0054, D428/D432).** Do the frame, its bindings and the cold rebuild still read one snapshot? Can a reader holding an old `Heights` see it mutate, or see a value from a later edit? Can the new structure share state that a later edit mutates in place?
2. **Correctness of the new extent-tree mechanism.**
   - Splices, inserts, removes, pins and equal-extent changes.
   - 100k rows.
   - Run the seeded list-output generators plain and cold.
3. **Steady frames and energy.** "No redraw in a steady frame" is an invariant.
   - Does the Slug expiry deadline wake the app at rest? Does a wake cause a frame, a redraw, a present or layout work?
   - After the glyphs expire, does the renderer go back to sleep with no further deadline?
   - Does a steady frame now allocate or take extra instructions? `steady_instr_measure` and `score.py --measure` cover this.
4. **Class 46 done right.**
   - Time comes only through `gui::clock`: no `Instant::now` and no wall time.
   - Replay stays deterministic.
   - A glyph in use is never evicted, whatever the frame rate: 1000 fps, variable rate, or a long idle gap followed by reuse.
   - A glyph is never kept forever.
5. **GPU resource release.** Releasing a grown buffer and its bind group while a frame in flight still references them is a use-after-free class on the GPU. Check the ordering against submission and presentation.
6. **Test independence.** Each red test must fail on the r1 base. Check whether the allocation counts and the Slug scenarios each have a broken variant that is caught.

## Rules

- Read-only. Write repros only in `crates/gui/tests/poc_las_*.rs`, or in a test module you add and delete yourself. Delete your files when done.
- Use `SHADCN_RS_AGENT=LIST-ALLOC-SLUG` and run filtered tests only.
- An IMPORTANT finding needs a code path and a repro you ran.
- IMA-KEYS is editing `crates/gui/src/layout/engine/*` at the same time. That is out of scope.
- Verdict: PASS or FAIL.
