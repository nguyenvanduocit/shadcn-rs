You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except repro tests.
- You may add a temporary repro only as a new file `crates/gui/tests/poc_dbc_<you>.rs` or `crates/shadcn/tests/poc_dbc_<you>.rs` (<you> = codex or claude). Remove it when done.
- Do not edit any other file. Another engineer is editing crates/gui/src/app.rs and profile/wire right now; ignore those diffs.
- No git writes.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-DBC-<you>.
- No /tmp. No full suites.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task DRAW-BATCH-COUNT (engine lane, D334 T4). The spec is in docs/research-2026-12-10-gpui-bounds-tree.md, item "T4 DRAW-BATCH-COUNT" (~line 291):
- Count GPU draw calls and pipeline/bind-group switches in `Drawn`.
- Compute an adjacency-optimal bound by reordering, with Skia's brute-force manager as the referee.
- Acceptance: a MEASURE line. The reordering decision rests on the ratio.

Files: crates/gui/src/gpu/batch.rs (new), crates/gui/src/gpu/frame.rs, crates/gui/src/gpu/mod.rs, crates/gui/src/scene.rs, crates/shadcn/tests/draw_batch_measure.rs (new), tools/measures.txt. The engineer's notes are in docs/m10/draw-batch-count-handoff.md.

Engineer's claims:
1. **Bound.** The bound is the run count of Skia's level order (kinds grouped within each level), capped at the runs of the order as drawn. It is a count that a reordering reaches, so it is at or above the true optimum. It is not a strict lower bound, which differs from the spec's wording.
2. **Counters.** `Counts` and `Drawn` gain `draws`, `pipeline_sets`, `bind_sets`, `runs`, `batch_runs` and `batch_bound`. The encoder's draw count equals the measure's on the four demos. Both count only the canvas pass; backdrop child passes are not counted.
3. **Tests** (`cargo test -p gui --lib gpu::batch`, 6 tests, plain and with GUI_COLD_CHECK=1):
   - The referee is an exhaustive search over every legal order on 1,000 seeded frames. It has its own overlap and run rules.
   - Two broken variants are caught: one ignores overlap, one moves draws across a barrier.
4. **MEASURE.** base 1/1/2 runs 1 bound 1; table 1/1/2 runs 1 bound 1; chart draws 2 runs 2 bound 2; menu draws 2 pipelines 1 binds 2 runs 1 bound 1. The bound is computed only with GUI_DRAW_BOUND=1, so the quadratic scan never runs on a normal frame.
5. **Harness.** The harness now measures the first whole-page frame, because the old dirty frame drew 0. The pages are written in the test, not taken from the verdict demos.

Look for:
- **Correctness of the counts.** Do the counts match what the encoder actually issues: data-chunk replay, Fill runs, barriers, clips, backdrop passes? Can a page draw something that is not counted?
- **Referee independence (class 11).** Is the referee truly independent? Would it catch a bound that is too low, i.e. one claiming fewer batches than any legal order reaches?
- **Steady and cold frames (class 12, 13).** Does any counter or the mirror (`PartDraws`) add per-frame work or allocation when GUI_DRAW_BOUND is unset?
- **Harness.** Is "first whole-page frame" a fair workload? Do the four pages say anything about real demos with many kinds (text + icons + images + paths)? Is the ratio claim (reordering gains nothing) supported?
- **Public API.** The new public `Drawn` fields fail the API snapshot until docs/api/gui.txt is regenerated. Is each field needed in the public API, or should it be crate-private?

You may run the filtered `gpu::batch` tests plain and cold, `cargo test -p shadcn --release --test draw_batch_measure -- --ignored --nocapture --test-threads=1` (check tools/measures.txt for the exact command), and your repro.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and repro output. Confirm the repro is removed. Be concise. Write the report to docs/m10/review-draw-batch-count-r1-<you>.md if you can write files.
