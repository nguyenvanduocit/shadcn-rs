You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except repro tests.
- You may add a temporary repro only as a new file `crates/gui/tests/poc_htm_<you>.rs` or `crates/shadcn/tests/poc_htm_<you>.rs` (<you> = codex or claude; a Claude reviewer may use the `repro_` prefix). Remove it when done.
- Do not edit any other file.
- No git writes.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-HTM-<you>.
- No /tmp. No full suites.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task HIT-TABLE-MEASURE (engine lane, measure only, D334 T2). The spec is docs/research-2026-12-10-gpui-bounds-tree.md, section (h) "T2" (~line 282).
- Count table walks, HitIndex builds and candidates per frame and per move in three scenarios: a resting pointer over a layout animation; a windowed 1M-row list scrolled by the compositor and by the UI; a scaled zoom preview.
- Acceptance: the counts are recorded, and compositor scroll and transform-only frames show 0 walks and 0 builds.
- Also folded in: issue 936 (`HitIndex::spaces_at` listing a space twice).

Files:
- crates/gui/src/clip.rs
- crates/gui/src/clip/index_gen.rs
- crates/gui/src/paint.rs
- crates/gui/src/inspect.rs
- crates/shadcn/tests/hit_table_measure.rs (new)
- tools/measures.txt

The engineer's notes are in docs/m10/hit-table-measure-handoff.md.

Engineer's claims:
1. **Counters.**
   - Index-build, table-walk, candidate and spaces-placed counters compile only under `cfg(test)` or gui's `testing` feature, so a normal build does no extra work.
   - `inspect::hit_work()` is hidden and testing-only, so the API snapshot is unchanged.
2. **MEASURE**, 10 frames or moves each, identical in release and with GUI_COLD_CHECK=1:
   - list wheel compositor 0/0;
   - list wheel ui 10/10;
   - list scroll ui 10/10;
   - list moves 0/0;
   - zoom signal 0/0;
   - zoom moves 0/0;
   - zoom anim resting 10 walks / 0 builds;
   - layout-anim resting 10/10;
   - layout-anim moving 10/10.
3. **Findings filed for T3** (not fixed here):
   - Issue 956: a running zoom animation walks the whole table every tick (`paint.rs:2073` → `tables()` at `paint.rs:1871`).
   - Issue 957: the windowed 1M-row list's UI frame walks and rebuilds the index on every 4 px compositor scroll, even with the row range unchanged.
4. **Issue 936.**
   - `HitIndex::place` keeps a space that is visited for every point out of the space tree.
   - The red test `clip::tests::a_space_mapped_for_every_point_is_listed_once` returned `[0, 0]` before the fix.
   - The generator now checks the same thing; it reported 4574 faults before the fix.

Look for:
- **Counter correctness.**
  - Does each counter count what its name says, at the place the work happens?
  - Is any walk, build or candidate path not counted? For example, a hit through the canvas AABB, a hover rehit, or a second `HitIndex` built elsewhere.
  - Could a count be charged to the wrong frame?
- **Scenario fairness.**
  - Do the three scenarios really drive the spec's workloads: a 1M-row windowed list, a compositor scroll versus a UI scroll, and a scaled zoom preview?
  - Is "0/0 on compositor scroll" asserted on the real compositor path, or does a shortcut make it trivially 0?
- **Issue 936 fix.**
  - Can it drop a space that must be found, e.g. a space with both loose boxes and finite boxes?
  - Does the generator's new check catch the old bug independently of `spaces_at` (class 11)?
- **Zero-cost claim (class 13).** With the feature off, is there truly no added work? With it on, can the counters overflow or allocate?
- **Issues 956 and 957.** Are they real, correctly attributed, and filed with a checkable repro?

You may run:
- the filtered clip tests plain and cold;
- the harness: `cargo test --release -p shadcn --test hit_table_measure -- --ignored --nocapture --test-threads=1`;
- your repro.

Final answer:
- Verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope.
- Each important finding needs its class, code path, repro code and repro output.
- Confirm the repro is removed.
- Be concise. Write the report to docs/m10/review-hit-table-measure-r1-<you>.md if you can write files.
